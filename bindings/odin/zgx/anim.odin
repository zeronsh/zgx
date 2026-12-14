// Motion: a style following a state's tween, spring or loop, and a state
// run to a value on a spring.
//
//	open := ui.state(false)
//	ui.column({
//		ui.animated(.Bg, ui.tween(open, ms = 300, from = ui.rgb(0x232e40), to = ui.rgb(0x5b8def))),
//		ui.animated(.X, ui.spring(open, from = 0, to = 24)),
//		ui.animated(.Opacity, ui.loop(from = 0.3, to = 1)),
//	})
//
// A bound style eases to the state's new value as it changes, in Rust,
// with no Odin called a frame and nothing asked of the display at rest.
// Without `from` and `to` it is the state's number (a flag's 0 or 1); with
// both, 0 maps to `from` and 1 to `to` (numbers, colours, theme colours).
//
// This area's numbers are `generated_anim.odin`'s, its C functions
// `crates/zgx-c/src/anim.rs`'s (declared in foreign.odin, whose
// `foreign import` is its file's alone), its
// views `zgx_script::native::areas::anim`'s; what it still lacks of Luau's
// API is `bindings/odin/parity/anim.txt`'s.
package zgx

import "core:fmt"
import "core:math"
import "base:runtime"
import "core:strconv"
import "core:strings"
import "core:unicode/utf8"

// What a bound style's 0 and 1 map to.
Anim_Value :: union {
	f32,
	Rgba,
	Color_Token,
	Token,
}
// A state a binding follows: a flag's 0 or 1, or a number.
Anim_Source :: union {
	Bool,
	Int,
	Num,
	F32,
}
// A curve and the state it follows: `ui.animated` binds a style to it.
Binding :: struct {
	tag:   u8,
	state: rawptr,
	spec:  rawptr,
}

@(private)
Raw_Anim :: struct {
	curve:              u32,
	ms:                 f32,
	stiffness, damping: f32,
	yoyo:               u32,
	fps:                f64,
	ease:               [^]u8,
	ease_len:           uint,
	from, to:           Raw_Prop,
}
@(private)
anim_end :: proc(v: Anim_Value) -> Raw_Prop {
	switch e in v {
	case f32:
		return {tag = TAG_NUM, a = transmute(u64)f64(e)}
	case Rgba:
		return {tag = TAG_COLOR, word = e.rgba}
	case Color_Token:
		return {tag = TAG_TOKEN, word = u32(e)}
	case Token:
		return {tag = TAG_TOKEN, word = e.id}
	}
	return {}
}
@(private)
say_why :: proc "c" (_, _: rawptr, at: [^]u8, len: uint) {
	context = handler_context
	fmt.eprintln("zgx:", string(at[:len]))
}
@(private)
binding :: proc(raw: Raw_Anim, source: Anim_Source) -> Binding {
	raw := raw
	b := Binding {
		spec = zgx_anim(&raw, say_why, nil, nil),
	}
	switch s in source {
	case Bool:
		b.tag, b.state = TAG_STATE_BOOL, rawptr(s)
	case Int:
		b.tag, b.state = TAG_STATE_INT, rawptr(s)
	case Num:
		b.tag, b.state = TAG_STATE_NUM, rawptr(s)
	case F32:
		b.tag, b.state = TAG_STATE_F32, rawptr(s)
	}
	return b
}

// `state`'s value eased over `ms` milliseconds by `ease` (an anime ease's
// name: `"out(3)"`, `"inOutQuad"`, `"cubicBezier(.2, 0, 0, 1)"`) as it
// changes, a change mid-way easing on from where it is.
tween :: proc(state: Anim_Source, ms: f32 = 250, ease := "", from: Anim_Value = nil, to: Anim_Value = nil) -> Binding {
	return binding({curve = 0, ms = ms, ease = raw_data(ease), ease_len = uint(len(ease)), from = anim_end(from), to = anim_end(to)}, state)
}
// `state`'s value followed on a spring as it changes.
spring :: proc(state: Anim_Source, stiffness: f32 = 260, damping: f32 = 24, from: Anim_Value = nil, to: Anim_Value = nil) -> Binding {
	return binding({curve = 1, stiffness = stiffness, damping = damping, from = anim_end(from), to = anim_end(to)}, state)
}
// 0 to 1 over `ms` milliseconds and back (or from 0 again, not `yoyo`),
// for as long as what it styles shows, at most `fps` frames a second.
loop :: proc(ms: f32 = 1000, ease := "", yoyo := true, fps: f64 = 0, from: Anim_Value = nil, to: Anim_Value = nil) -> Binding {
	return binding({curve = 2, ms = ms, yoyo = u32(yoyo), fps = fps, ease = raw_data(ease), ease_len = uint(len(ease)), from = anim_end(from), to = anim_end(to)}, nil)
}
// The style `s` following `b`.
animated :: proc(s: Style, b: Binding) -> Prop {
	return {prop = EXTRA_ANIM, tag = b.tag, word = u32(s), a = u64(uintptr(b.state)), b = u64(uintptr(b.spec))}
}

// How `ui.spring_to` runs: stiffness and damping, or with `response` (ms,
// one undamped swing) SwiftUI's `response` and `bounce`; its speed as it
// starts (units a second); where the spring itself begins (NaN: the
// state's value), the state held until the spring passes it; a delay, and
// the most it runs before it lands (ms).
Spring_To :: struct {
	stiffness, damping, response, bounce: f32,
	velocity:                             f64,
	from:                                 Maybe(f64),
	delay, most:                          f32,
}
@(private)
Raw_Spring_To :: struct {
	stiffness, damping, response, bounce: f32,
	velocity, from:                       f64,
	delay, most:                          f32,
}
Spring_Run :: distinct rawptr
@(private)
call_done :: proc "c" (data, user: rawptr) {
	context = handler_context
	context.user_ptr = user if user != nil else context.user_ptr
	(cast(proc())data)()
}
// `state` run to `target` on a spring, a frame at a time in Rust: for a
// value something else also writes (a page a drag lets go). `done` as it
// rests, with `context.user_ptr` set to `data` if given. Stop it
// (`ui.spring_stop`) to let go of its handle.
spring_to :: proc(state: Num, target: f64, opts := Spring_To{}, done: proc() = nil, data: rawptr = nil) -> Spring_Run {
	raw := Raw_Spring_To {
		stiffness = opts.stiffness,
		damping   = opts.damping,
		response  = opts.response,
		bounce    = opts.bounce,
		velocity  = opts.velocity,
		from      = opts.from.? or_else math.nan_f64(),
		delay     = opts.delay,
		most      = opts.most,
	}
	return Spring_Run(zgx_spring_to(rawptr(state), target, &raw, call_done if done != nil else nil, rawptr(done), data))
}
// Stops a run where it is (no `done`), letting go of its handle: its speed,
// for the next run to carry.
spring_stop :: proc(run: Spring_Run) -> f64 {return zgx_spring_stop(rawptr(run))}

// anime: elements animated by their ids and classes (`ui.id`, `ui.class`),
// as Luau's anime.animate animates a script's, each frame in Rust.
//
//	a := ui.animate("#card", {{"x", 240}, {"opacity", 0.4}, {"backgroundColor", "#5b8def"}},
//		{duration = 600, ease = "outBack", on_complete = landed})
//	ui.animation_reverse(a)
//	ui.release_animation(a)  // it plays on: the handle is let go of
//
// A value is a number, a text (`"+=40"`, `"50%"`, `"20deg"`, a colour), a
// list of keyframes (the first where it starts), a `Tween` (its own `from`,
// duration, delay and ease) or a value per target (`Per_Target`). An
// animation plays whether its handle is held or not; holding it lets the
// app pause, seek or reverse it, and each handle is let go of once.

// An animation `ui.animate`, `ui.timeline` or `ui.timer` made: the app's
// until `ui.release_animation`.
Animation :: distinct rawptr

// A property's value.
Anime_Value :: union {
	f64,
	string,
	[]Anime_Value,
	Tween,
	Per_Target,
	Stagger,
	Path_Value,
}
// One tween of a property: where it goes (and from where), when and how.
// A duration or delay below 0 is the animation's; `composition` and
// `modifier`, when set, are this tween's own rather than the animation's.

// A duration or delay left 0 is the animation's.
Tween :: struct {
	to, from:        Anime_Scalar,
	duration, delay: f64,
	ease:            string,
	composition:     string,
	modifier:        Modifier,
}
Anime_Scalar :: union {
	f64,
	string,
}
// A value for each target: `index` of `count`.
Per_Target :: struct {
	f:    proc(index, count: int, data: rawptr) -> f64,
	data: rawptr,
}
// A property animated, by its anime name: `x`, `y`, `scale`, `rotate`,
// `opacity`, `width`, `height`, `backgroundColor`, `borderRadius`… (Luau's
// anime takes the same, `docs/reference/`).
Anime_Prop :: struct {
	name:  string,
	value: Anime_Value,
}
// How an animation plays. Times are milliseconds; `duration` and `delay`
// may vary by target (a `Per_Target`), and nil is anime's (1000, 0).
// `loop` -1 repeats forever; `playback_ease` eases the whole of each pass
// (anime's `playbackEase`), over each property's own. Callbacks get the
// animation, lent for the call: `on_update` and `on_render` each frame it
// changes.
Animate :: struct {
	duration, delay:                        Anime_Value,
	ease, playback_ease:                    string,
	loop:                                   int,
	loop_delay:                             f64,
	alternate, reversed:                    bool,
	paused:                                 bool,
	playback_rate, frame_rate:              f64,
	composition:                            string,
	id:                                     string,
	modifier:                               Modifier,
	on_begin, on_complete, on_loop:         proc(a: Animation),
	on_pause, on_update, on_before_update:  proc(a: Animation),
	on_render:                              proc(a: Animation),
	// Each `on_` handler runs with `context.user_ptr` set to it: which card,
	// of many sharing one proc.
	data:                                   rawptr,
	// Played as the page scrolls rather than as it's made (anime's
	// `autoplay = onScroll(…)`): `ui.on_scroll`.
	scroll:                                 Maybe(On_Scroll),
	// Property sets in turn, or by percentage of the duration where any
	// has an `at` (anime's `keyframes`), after the properties animated.
	keyframes:                              []Keyframe,
}
// One of `Animate.keyframes`: the properties it sets and how it gets
// there. In turn, each takes `duration` (the animation's shared among them
// at 0) after `delay`; placed by `at` (0 to 100: `{at = 50}` is anime's
// `["50%"]`), each runs from the stop before, the first at 0 where the
// properties start.
Keyframe :: struct {
	props:           []Anime_Prop,
	at:              Maybe(f64),
	duration, delay: f64,
	ease:            string,
}

@(private)
Raw_Anime_Value :: struct {
	tag:        u32,
	num:        f64,
	text:       [^]u8,
	len:        uint,
	ptr:        rawptr,
	data, user: rawptr,
}
@(private)
Raw_Anime_Clip_Fn :: #type proc "c" (animation: rawptr, data, user: rawptr)
@(private)
Raw_Anime_Target_Fn :: #type proc "c" (index, count: u32, out: ^Raw_Anime_Value, data, user: rawptr)

@(private)
ANIME_NIL :: 0
@(private)
ANIME_NUM :: 2
@(private)
ANIME_TEXT :: 3
@(private)
ANIME_TABLE :: 4
@(private)
ANIME_CALLBACK :: 5
@(private)
ANIME_NUM_FN :: 6
@(private)
ANIME_TARGET_FN :: 7
@(private)
ANIME_STAGGER :: 8
@(private)
ANIME_ROUND :: 9
@(private)
ANIME_DRAG_FN :: 16
@(private)
ANIME_PATH :: 17
@(private)
ANIME_SCROLL :: 18

@(private)
anime_called :: proc "c" (animation: rawptr, data, user: rawptr) {
	context = handler_context
	context.user_ptr = user if user != nil else context.user_ptr
	(cast(proc(a: Animation))data)(Animation(animation))
}
@(private)
anime_per_target :: proc "c" (index, count: u32, out: ^Raw_Anime_Value, data, user: rawptr) {
	context = handler_context
	f := cast(proc(index, count: int, data: rawptr) -> f64)data
	out^ = {tag = ANIME_NUM, num = f(int(index), int(count), user)}
}
@(private)
anime_num :: proc "c" (n: f64, data, _: rawptr) -> f64 {
	context = handler_context
	return (cast(proc(n: f64) -> f64)data)(n)
}
@(private)
anime_modifier :: proc(m: Modifier) -> Raw_Anime_Value {
	switch v in m {
	case proc(n: f64) -> f64:
		return {tag = ANIME_NUM_FN, ptr = rawptr(anime_num), data = rawptr(v)}
	case Round:
		return {tag = ANIME_ROUND, num = f64(v)}
	}
	return {}
}
@(private)
anime_put :: proc(table: rawptr, key: string, v: Raw_Anime_Value) {
	v := v
	zgx_anime_put(table, raw_data(key) if key != "" else nil, uint(len(key)), &v)
}
@(private)
anime_text :: proc(s: string) -> Raw_Anime_Value {
	return {tag = ANIME_TEXT, text = raw_data(s), len = uint(len(s))}
}
@(private)
anime_scalar :: proc(v: Anime_Scalar) -> Raw_Anime_Value {
	switch s in v {
	case f64:
		return {tag = ANIME_NUM, num = s}
	case string:
		return anime_text(s)
	}
	return {}
}
// `v` as the C ABI takes it: a table made for a list or a tween.
@(private)
anime_raw :: proc(v: Anime_Value) -> Raw_Anime_Value {
	switch e in v {
	case f64:
		return {tag = ANIME_NUM, num = e}
	case string:
		return anime_text(e)
	case []Anime_Value:
		t := zgx_anime_table_new()
		for item in e {
			anime_put(t, "", anime_raw(item))
		}
		return {tag = ANIME_TABLE, ptr = t}
	case Tween:
		t := zgx_anime_table_new()
		if e.to != nil {anime_put(t, "to", anime_scalar(e.to))}
		if e.from != nil {anime_put(t, "from", anime_scalar(e.from))}
		if e.duration > 0 {anime_put(t, "duration", {tag = ANIME_NUM, num = e.duration})}
		if e.delay > 0 {anime_put(t, "delay", {tag = ANIME_NUM, num = e.delay})}
		if e.ease != "" {anime_put(t, "ease", anime_text(e.ease))}
		if e.composition != "" {anime_put(t, "composition", anime_text(e.composition))}
		if e.modifier != nil {anime_put(t, "modifier", anime_modifier(e.modifier))}
		return {tag = ANIME_TABLE, ptr = t}
	case Per_Target:
		return {tag = ANIME_TARGET_FN, ptr = rawptr(anime_per_target), data = rawptr(e.f), user = e.data}
	case Stagger:
		t := zgx_anime_table_new()
		if e.to != nil {
			range := zgx_anime_table_new()
			anime_put(range, "", anime_scalar(e.value))
			anime_put(range, "", anime_scalar(e.to))
			anime_put(t, "value", {tag = ANIME_TABLE, ptr = range})
		} else {
			anime_put(t, "value", anime_scalar(e.value))
		}
		if start, ok := e.start.?; ok {anime_put(t, "start", {tag = ANIME_NUM, num = start})}
		if e.from != nil {anime_put(t, "from", anime_scalar(e.from))}
		if e.reversed {anime_put(t, "reversed", {tag = 1, num = 1})}
		if e.ease != "" {anime_put(t, "ease", anime_text(e.ease))}
		if e.grid != {} {
			grid := zgx_anime_table_new()
			anime_put(grid, "", {tag = ANIME_NUM, num = f64(e.grid[0])})
			anime_put(grid, "", {tag = ANIME_NUM, num = f64(e.grid[1])})
			anime_put(t, "grid", {tag = ANIME_TABLE, ptr = grid})
		}
		if e.axis != "" {anime_put(t, "axis", anime_text(e.axis))}
		if e.total > 0 {anime_put(t, "total", {tag = ANIME_NUM, num = f64(e.total)})}
		if e.use.f != nil {anime_put(t, "use", anime_raw(e.use))}
		if e.modifier != nil {anime_put(t, "modifier", anime_modifier(e.modifier))}
		return {tag = ANIME_STAGGER, ptr = t}
	case Path_Value:
		return {tag = ANIME_PATH, ptr = e.path, num = f64(e.axis)}
	}
	return {}
}
@(private)
anime_params :: proc(props: []Anime_Prop, opts: Animate) -> rawptr {
	t := zgx_anime_table_new()
	for p in props {
		anime_put(t, p.name, anime_raw(p.value))
	}
	if opts.duration != nil {anime_put(t, "duration", anime_raw(opts.duration))}
	if opts.delay != nil {anime_put(t, "delay", anime_raw(opts.delay))}
	if opts.ease != "" {anime_put(t, "ease", anime_text(opts.ease))}
	if opts.playback_ease != "" {anime_put(t, "playbackEase", anime_text(opts.playback_ease))}
	if opts.loop != 0 {
		anime_put(t, "loop", {tag = 1, num = 1} if opts.loop < 0 else {tag = ANIME_NUM, num = f64(opts.loop)})
	}
	if opts.loop_delay > 0 {anime_put(t, "loopDelay", {tag = ANIME_NUM, num = opts.loop_delay})}
	if opts.alternate {anime_put(t, "alternate", {tag = 1, num = 1})}
	if opts.reversed {anime_put(t, "reversed", {tag = 1, num = 1})}
	if opts.paused {anime_put(t, "autoplay", {tag = 1, num = 0})}
	if opts.playback_rate != 0 {anime_put(t, "playbackRate", {tag = ANIME_NUM, num = opts.playback_rate})}
	if opts.frame_rate != 0 {anime_put(t, "frameRate", {tag = ANIME_NUM, num = opts.frame_rate})}
	if opts.composition != "" {anime_put(t, "composition", anime_text(opts.composition))}
	if opts.id != "" {anime_put(t, "id", anime_text(opts.id))}
	if opts.modifier != nil {anime_put(t, "modifier", anime_modifier(opts.modifier))}
	callback :: proc(t: rawptr, name: string, f: proc(a: Animation), data: rawptr) {
		if f != nil {
			anime_put(t, name, {tag = ANIME_CALLBACK, ptr = rawptr(anime_called), data = rawptr(f), user = data})
		}
	}
	callback(t, "onBegin", opts.on_begin, opts.data)
	callback(t, "onComplete", opts.on_complete, opts.data)
	callback(t, "onLoop", opts.on_loop, opts.data)
	callback(t, "onPause", opts.on_pause, opts.data)
	callback(t, "onUpdate", opts.on_update, opts.data)
	callback(t, "onBeforeUpdate", opts.on_before_update, opts.data)
	callback(t, "onRender", opts.on_render, opts.data)
	if scroll, ok := opts.scroll.?; ok {anime_put(t, "autoplay", {tag = ANIME_SCROLL, ptr = scroll_params(scroll)})}
	if len(opts.keyframes) > 0 {anime_put(t, "keyframes", {tag = ANIME_TABLE, ptr = anime_keyframes(opts.keyframes)})}
	return t
}
// `Animate.keyframes` as anime takes them: a list, or stops by percentage
// once any has an `at`.
@(private)
anime_keyframes :: proc(frames: []Keyframe) -> rawptr {
	placed := false
	for f in frames {placed ||= f.at != nil}
	t := zgx_anime_table_new()
	for f in frames {
		frame := zgx_anime_table_new()
		for p in f.props {anime_put(frame, p.name, anime_raw(p.value))}
		if f.duration > 0 {anime_put(frame, "duration", {tag = ANIME_NUM, num = f.duration})}
		if f.delay > 0 {anime_put(frame, "delay", {tag = ANIME_NUM, num = f.delay})}
		if f.ease != "" {anime_put(frame, "ease", anime_text(f.ease))}
		if !placed {
			anime_put(t, "", {tag = ANIME_TABLE, ptr = frame})
			continue
		}
		buf: [40]u8
		key := strings.builder_from_bytes(buf[:])
		strings.write_float(&key, f.at.? or_else 0, 'g', -1, 64)
		strings.write_byte(&key, '%')
		anime_put(t, strings.to_string(key), {tag = ANIME_TABLE, ptr = frame})
	}
	return t
}

// What an animation moves: the elements a selector names (`"#card"`,
// `".row"`, several comma-separated), or those holding a ref (each card
// of a list its own, with no id to name it by).
Anime_Targets :: union {
	string,
	Ref,
}
// `targets` as a selector: an element holding a ref has a class named for
// it while animations run.
@(private)
anime_selector :: proc(targets: Anime_Targets, buf: []u8) -> string {
	switch t in targets {
	case string:
		return t
	case Ref:
		prefix := ".zgx-ref-"
		copy(buf, prefix)
		return string(buf[:len(prefix) + len(strconv.write_uint(buf[len(prefix):], u64(uintptr(t)), 16))])
	}
	return ""
}

// Animates by `props`: the elements `targets` names (`Anime_Targets`: a
// selector, or those holding a ref), number states (each a target of its own, as a
// Luau state: its number animated whatever the property is named), or
// `Anime_Fields` (one target whose properties are the states, each by its
// name, as a Luau table's fields). The animation, the app's until
// `ui.release_animation` (it plays on without it). Nil, and why said,
// before an interface shows or for a value that isn't one.
//
//	ui.animate(count, {{"value", 100}}, {duration = 600})
//	ui.animate(ui.Anime_Fields{{"x", x}, {"y", y}}, {{"x", 240}, {"y", 80}})
animate :: proc {
	animate_elements,
	animate_state,
	animate_states,
	animate_fields,
}
@(require_results)
animate_elements :: proc(targets: Anime_Targets, props: []Anime_Prop, opts := Animate{}) -> Animation {
	buf: [32]u8
	targets := anime_selector(targets, buf[:])
	return Animation(zgx_animate(raw_data(targets), uint(len(targets)), anime_params(props, opts), say_why, nil, nil))
}
@(require_results)
animate_state :: proc(state: Num, props: []Anime_Prop, opts := Animate{}) -> Animation {
	return animate_states({state}, props, opts)
}
@(require_results)
animate_states :: proc(states: []Num, props: []Anime_Prop, opts := Animate{}) -> Animation {
	raw := anime_states(states)
	return Animation(zgx_animate_states(raw_data(raw), uint(len(raw)), false, anime_params(props, opts), say_why, nil, nil))
}
@(require_results)
animate_fields :: proc(fields: Anime_Fields, props: []Anime_Prop, opts := Animate{}) -> Animation {
	raw := anime_fields(fields)
	return Animation(zgx_animate_states(raw_data(raw), uint(len(raw)), true, anime_params(props, opts), say_why, nil, nil))
}
// Number states animated as one target's properties, each by its name.
Anime_Fields :: distinct []Anime_Field
Anime_Field :: struct {
	name:  string,
	state: Num,
}
@(private)
Raw_Anime_State :: struct {
	name:  Raw_Str,
	state: rawptr,
}
@(private)
anime_states :: proc(states: []Num) -> []Raw_Anime_State {
	raw := make([]Raw_Anime_State, len(states), context.temp_allocator)
	for s, i in states {raw[i] = {{}, rawptr(s)}}
	return raw
}
@(private)
anime_fields :: proc(fields: Anime_Fields) -> []Raw_Anime_State {
	raw := make([]Raw_Anime_State, len(fields), context.temp_allocator)
	for f, i in fields {raw[i] = {raw_str(f.name), rawptr(f.state)}}
	return raw
}
// Sets `props` now on the elements `targets` names, or on number states
// (as `animate` takes them), taking each from any animation holding it
// (anime's `utils.set`).
set_now :: proc {
	set_now_elements,
	set_now_state,
	set_now_fields,
}
set_now_elements :: proc(targets: Anime_Targets, props: []Anime_Prop) -> bool {
	buf: [32]u8
	targets := anime_selector(targets, buf[:])
	return zgx_anime_set(raw_data(targets), uint(len(targets)), anime_params(props, {}), say_why, nil, nil)
}
set_now_state :: proc(state: Num, props: []Anime_Prop) -> bool {
	raw := anime_states({state})
	return zgx_anime_set_states(raw_data(raw), 1, false, anime_params(props, {}), say_why, nil, nil)
}
set_now_fields :: proc(fields: Anime_Fields, props: []Anime_Prop) -> bool {
	raw := anime_fields(fields)
	return zgx_anime_set_states(raw_data(raw), uint(len(raw)), true, anime_params(props, {}), say_why, nil, nil)
}
// Lets go of an animation's handle: it plays on while the interface shows.
release_animation :: proc(a: Animation) {zgx_animation_release(rawptr(a))}
// Calls `f` once `a` completes (at once if it has), with `context.user_ptr`
// set to `data` if given.
animation_then :: proc(a: Animation, f: proc(a: Animation), data: rawptr = nil) {
	zgx_animation_then(rawptr(a), anime_called, rawptr(f), data)
}

@(private)
anime_do :: proc(a: Animation, op: u32, arg: f64 = 0) -> f64 {return zgx_animation_do(rawptr(a), op, arg)}

animation_play :: proc(a: Animation) {anime_do(a, 0)}
animation_pause :: proc(a: Animation) {anime_do(a, 1)}
animation_resume :: proc(a: Animation) {anime_do(a, 2)}
animation_restart :: proc(a: Animation) {anime_do(a, 3)}
animation_reverse :: proc(a: Animation) {anime_do(a, 4)}
animation_alternate :: proc(a: Animation) {anime_do(a, 5)}
// To its end, as if it played there.
animation_complete :: proc(a: Animation) {anime_do(a, 6)}
// Stopped where it is.
animation_cancel :: proc(a: Animation) {anime_do(a, 7)}
// Stopped, what it animated as it was before.
animation_revert :: proc(a: Animation) {anime_do(a, 8)}
// To its start, paused.
animation_reset :: proc(a: Animation) {anime_do(a, 9)}
// Its per-target values asked again as it next plays.
animation_refresh :: proc(a: Animation) {anime_do(a, 10)}
// Built now (what it targets found): its duration then known.
animation_init :: proc(a: Animation) {anime_do(a, 11)}
animation_seek :: proc(a: Animation, ms: f64) {anime_do(a, 12, ms)}
// Its duration made `ms`, every part scaled.
animation_stretch :: proc(a: Animation, ms: f64) {anime_do(a, 13, ms)}
animation_set_speed :: proc(a: Animation, speed: f64) {anime_do(a, 14, speed)}
animation_set_progress :: proc(a: Animation, progress: f64) {anime_do(a, 15, progress)}
animation_set_paused :: proc(a: Animation, paused: bool) {anime_do(a, 16, 1 if paused else 0)}
animation_current_time :: proc(a: Animation) -> f64 {return anime_do(a, 32)}
animation_duration :: proc(a: Animation) -> f64 {return anime_do(a, 33)}
animation_iteration_duration :: proc(a: Animation) -> f64 {return anime_do(a, 34)}
animation_progress :: proc(a: Animation) -> f64 {return anime_do(a, 35)}
animation_iteration_progress :: proc(a: Animation) -> f64 {return anime_do(a, 36)}
animation_iteration_current_time :: proc(a: Animation) -> f64 {return anime_do(a, 37)}
animation_current_iteration :: proc(a: Animation) -> int {return int(anime_do(a, 38))}
animation_paused :: proc(a: Animation) -> bool {return anime_do(a, 39) != 0}
animation_began :: proc(a: Animation) -> bool {return anime_do(a, 40) != 0}
animation_completed :: proc(a: Animation) -> bool {return anime_do(a, 41) != 0}
animation_reversed :: proc(a: Animation) -> bool {return anime_do(a, 42) != 0}
animation_speed :: proc(a: Animation) -> f64 {return anime_do(a, 43)}
// Its number, one per animation the interface made.
animation_id :: proc(a: Animation) -> int {return int(anime_do(a, 44))}

// A value that differs per target by its distance from `from` (an index,
// or "first", "center", "last", "random"), in a line or a `grid` (columns,
// rows; `axis` "x" or "y" counts one way): `value` per step, or with `to`
// a range spread over the targets, as anime's `stagger` makes.
//
//	ui.animate(".dot", {{"y", -12}}, {delay = ui.stagger(60, from = "center")})
//	ui.animate(".bar", {{"rotate", ui.stagger(-30, to = 30)}})
Stagger :: struct {
	value, to:  Anime_Scalar,
	start:      Maybe(f64),
	from:       Anime_Scalar,
	reversed:   bool,
	ease:       string,
	grid:       [2]int,
	axis:       string,
	total:      int,
	// Each target's index, if not its place.
	use:        Per_Target,
	modifier:   Modifier,
}
stagger :: proc(
	value: Anime_Scalar,
	to: Anime_Scalar = nil,
	from: Anime_Scalar = nil,
	start: Maybe(f64) = nil,
	reversed := false,
	ease := "",
	grid := [2]int{},
	axis := "",
	total := 0,
	use := Per_Target{},
	modifier: Modifier = nil,
) -> Stagger {
	return {value, to, start, from, reversed, ease, grid, axis, total, use, modifier}
}
// What a value goes through as it's written: a proc (called each frame it
// writes) or `ui.round(decimals)` (in Rust, with no Odin called).
Modifier :: union {
	proc(n: f64) -> f64,
	Round,
}
Round :: distinct int
// Rounds to `decimals` (anime's `utils.round(decimals)`), in Rust.
round :: proc(decimals: int) -> Modifier {return Round(decimals)}
// An ease by its name and parameters, as anime's `eases.<name>(...)`
// makes: `ui.ease("outElastic", 1, 0.5)` is `"outElastic(1,0.5)"` (each
// number as it reads back exactly), in the temporary allocator. Any `ease`
// takes the name itself too, and its text: `"steps(4, true)"` jumps at
// each step's start.
ease :: proc(name: string, params: ..f64) -> string {
	if len(params) == 0 {return name}
	b := strings.builder_make(context.temp_allocator)
	strings.write_string(&b, name)
	strings.write_byte(&b, '(')
	for p, i in params {
		if i > 0 {strings.write_byte(&b, ',')}
		strings.write_float(&b, p, 'g', -1, 64)
	}
	strings.write_byte(&b, ')')
	return strings.to_string(b)
}

// Springs as eases (anime's createSpring and spring): a `spring(…)` ease,
// in the temporary allocator, for any `ease`. What it eases without a
// duration of its own lasts as long as the spring takes to settle.
//
//	ui.animate("#card", {{"x", 240}}, {ease = ui.spring_ease(bounce = 0.4, duration = 500)})
create_spring :: proc(mass: f64 = 1, stiffness: f64 = 100, damping: f64 = 10, velocity: f64 = 0) -> string {
	return ease("spring", mass, stiffness, damping, velocity)
}
// A spring by how much it bounces (-1 to 1, 0 not at all) and about how
// long it takes, in ms (anime's `spring`).
spring_ease :: proc(bounce: f64 = 0.5, duration: f64 = 628) -> string {
	p: [4]f64
	zgx_anime_spring(bounce, duration, &p[0])
	return ease("spring", ..p[:])
}

// Animatables (anime's createAnimatable): properties of what `targets`
// names, each animated to a new value as the app asks, a frame at a time
// in Rust: for following the pointer and similar. Each property has its
// own duration and ease, or the animatable's.
//
//	follow := ui.create_animatable("#dot", {{name = "x", duration = 400}, {name = "y"}}, ease = "out(3)")
//	ui.animatable_to(follow, "x", pointer_x)
//	ui.release_animatable(follow)
Animatable :: distinct rawptr
Animatable_Prop :: struct {
	name:     string,
	// Nil: the animatable's.
	duration: Maybe(f64),
	ease:     string,
	modifier: Modifier,
}
@(require_results)
create_animatable :: proc(
	targets: Anime_Targets,
	props: []Animatable_Prop,
	duration: f64 = -1,
	ease := "",
	modifier: Modifier = nil,
	composition := "",
) -> Animatable {
	t := zgx_anime_table_new()
	for p in props {
		own := zgx_anime_table_new()
		if d, ok := p.duration.?; ok {anime_put(own, "duration", {tag = ANIME_NUM, num = d})}
		if p.ease != "" {anime_put(own, "ease", anime_text(p.ease))}
		if p.modifier != nil {anime_put(own, "modifier", anime_modifier(p.modifier))}
		anime_put(t, p.name, {tag = ANIME_TABLE, ptr = own})
	}
	if duration >= 0 {anime_put(t, "duration", {tag = ANIME_NUM, num = duration})}
	if ease != "" {anime_put(t, "ease", anime_text(ease))}
	if modifier != nil {anime_put(t, "modifier", anime_modifier(modifier))}
	if composition != "" {anime_put(t, "composition", anime_text(composition))}
	buf: [32]u8
	targets := anime_selector(targets, buf[:])
	return Animatable(zgx_anime_animatable(raw_data(targets), uint(len(targets)), t, say_why, nil, nil))
}
// Animates `a`'s property `name` to `value`, in `duration` ms and by
// `ease` where given (its own otherwise): false for a property it hasn't.
animatable_to :: proc(a: Animatable, name: string, value: Anime_Scalar, duration: f64 = -1, ease := "") -> bool {
	v := anime_scalar(value)
	return zgx_animatable_to(
		rawptr(a), raw_data(name), uint(len(name)), &v,
		duration if duration >= 0 else math.nan_f64(),
		raw_data(ease) if ease != "" else nil, uint(len(ease)),
		say_why, nil, nil,
	)
}
// `a`'s property `name` now, of its first target (as `ui.utils_get`).
animatable_get :: proc(a: Animatable, name: string, allocator := context.allocator) -> Anime_Scalar {
	into := Anime_Got{ctx = context}
	into.ctx.allocator = allocator
	num: f64
	switch zgx_animatable_get(rawptr(a), raw_data(name), uint(len(name)), &num, anime_got, &into, nil) {
	case ANIME_NUM:
		return num
	case ANIME_TEXT:
		return into.text
	}
	return nil
}
// Stops what `a` plays where it is.
animatable_cancel :: proc(a: Animatable) {zgx_animatable_stop(rawptr(a), false)}
// Stops what `a` plays, what it animated as it was before.
animatable_revert :: proc(a: Animatable) {zgx_animatable_stop(rawptr(a), true)}
// Lets go of `a`'s handle: what it plays plays on.
release_animatable :: proc(a: Animatable) {zgx_animatable_release(rawptr(a))}

// Scopes (anime's createScope): the animations made in `scope_add` take
// the scope's `defaults` (where they give none of their own) and revert
// together.
//
//	s := ui.create_scope(ui.Animate{duration = 300, ease = "out(2)"})
//	ui.scope_add(s, proc(s: ui.Scope) {ui.release_animation(ui.animate(".card", {{"y", 0}}))})
//	ui.scope_revert(s)
Scope :: distinct rawptr
@(require_results)
create_scope :: proc(defaults: Maybe(Animate) = nil) -> Scope {
	d, ok := defaults.?
	return Scope(zgx_anime_scope(anime_params(nil, d) if ok else nil))
}
// Calls `f` with `s`, the animations it makes `s`'s, and `context.user_ptr`
// set to `data` if given: false before an interface shows.
scope_add :: proc(s: Scope, f: proc(s: Scope), data: rawptr = nil) -> bool {
	called :: proc "c" (scope, data, user: rawptr) {
		context = handler_context
		context.user_ptr = user if user != nil else context.user_ptr
		(cast(proc(s: Scope))data)(Scope(scope))
	}
	return zgx_scope_add(rawptr(s), called, rawptr(f), data)
}
// Reverts every animation `s` holds.
scope_revert :: proc(s: Scope) {zgx_scope_revert(rawptr(s))}
// Lets go of `s`'s handle: its animations play on.
release_scope :: proc(s: Scope) {zgx_scope_release(rawptr(s))}

// Text in pieces to animate one by one (anime's `text.split`): a row of
// texts, one per character or (`words`) per word, each of class
// `class_name` ("char" or "word" unless given) for `ui.animate` to find;
// `style` is each piece's, `props` the row's. A space between words is a
// piece of no class.
//
//	ui.text_split("Hello", class_name = "letter")
//	ui.animate(".letter", {{"y", -8}}, {delay = ui.stagger(40)})
text_split :: proc(s: string, words := false, class_name := "", style: []Arg = nil, props: []Arg = nil) -> Node {
	name := class_name if class_name != "" else ("word" if words else "char")
	row_args := make([dynamic]Arg, context.temp_allocator)
	append(&row_args, flex_wrap(), items(.Baseline))
	for p in props {append(&row_args, p)}
	piece :: proc(row_args: ^[dynamic]Arg, s, name: string, style: []Arg) {
		args := make([dynamic]Arg, context.temp_allocator)
		append(&args, s)
		if s != " " {append(&args, class(name))}
		for a in style {append(&args, a)}
		append(row_args, text(args[:]))
	}
	if !words {
		for r, i in s {
			piece(&row_args, s[i:i + utf8.rune_size(r)], name, style)
		}
		return row(row_args[:])
	}
	space :: proc(c: u8) -> bool {return c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\v' || c == '\f'}
	i := 0
	for i < len(s) {
		start := i
		for i < len(s) && space(s[i]) {i += 1}
		if i == len(s) {break}
		spaced := i > start
		word := i
		for i < len(s) && !space(s[i]) {i += 1}
		if spaced {piece(&row_args, " ", name, style)}
		piece(&row_args, s[word:i], name, style)
	}
	return row(row_args[:])
}

// Timelines and timers (anime's createTimeline and createTimer): a
// timeline plays what is added to it, each at a position `at` (nil: after
// what it has; a time, "+=100", "-=100", "<" where the last ends, "<<"
// where it starts, a label, "label+=50"), its children taking `defaults`;
// a timer is an animation of nothing, its callbacks and time, endless
// without a duration.
//
//	tl := ui.timeline(defaults = ui.Animate{duration = 300, ease = "inOut(2)"})
//	ui.timeline_add(tl, "#card", {{"x", 100}})
//	ui.timeline_label(tl, "shown")
//	ui.timeline_add(tl, ".dot", {{"opacity", 1}}, {delay = ui.stagger(60)}, at = "shown-=100")
//	ui.timeline_call(tl, done)
@(require_results)
timeline :: proc(opts := Animate{}, defaults: Maybe(Animate) = nil) -> Animation {
	t := anime_params(nil, opts)
	if d, ok := defaults.?; ok {anime_put(t, "defaults", {tag = ANIME_TABLE, ptr = anime_params(nil, d)})}
	return Animation(zgx_anime_timeline(t, say_why, nil, nil))
}
@(require_results)
timer :: proc(opts := Animate{}) -> Animation {
	return Animation(zgx_anime_timer(anime_params(nil, opts), say_why, nil, nil))
}
@(private)
anime_at :: proc(at: Anime_Scalar, raw: ^Raw_Anime_Value) -> ^Raw_Anime_Value {
	if at == nil {return nil}
	raw^ = anime_scalar(at)
	return raw
}
// Adds an animation to `tl` of what `targets` names (`Anime_Targets`), or
// of number states (as `animate` takes them): false for no timeline.
timeline_add :: proc {
	timeline_add_elements,
	timeline_add_state,
	timeline_add_fields,
}
timeline_add_elements :: proc(tl: Animation, targets: Anime_Targets, props: []Anime_Prop, opts := Animate{}, at: Anime_Scalar = nil) -> bool {
	raw: Raw_Anime_Value
	buf: [32]u8
	targets := anime_selector(targets, buf[:])
	params := anime_params(props, opts)
	return zgx_timeline_add(rawptr(tl), raw_data(targets), uint(len(targets)), params, anime_at(at, &raw), false, say_why, nil, nil)
}
timeline_add_state :: proc(tl: Animation, state: Num, props: []Anime_Prop, opts := Animate{}, at: Anime_Scalar = nil) -> bool {
	raw: Raw_Anime_Value
	states := anime_states({state})
	return zgx_timeline_add_states(rawptr(tl), raw_data(states), 1, false, anime_params(props, opts), anime_at(at, &raw), false, say_why, nil, nil)
}
timeline_add_fields :: proc(tl: Animation, fields: Anime_Fields, props: []Anime_Prop, opts := Animate{}, at: Anime_Scalar = nil) -> bool {
	raw: Raw_Anime_Value
	states := anime_fields(fields)
	return zgx_timeline_add_states(rawptr(tl), raw_data(states), uint(len(states)), true, anime_params(props, opts), anime_at(at, &raw), false, say_why, nil, nil)
}
// Adds a timer of `opts` to `tl`.
timeline_add_timer :: proc(tl: Animation, opts: Animate, at: Anime_Scalar = nil) -> bool {
	raw: Raw_Anime_Value
	return zgx_timeline_add(rawptr(tl), nil, 0, anime_params(nil, opts), anime_at(at, &raw), false, say_why, nil, nil)
}
// Sets `props` on what `targets` names as `tl` passes `at`.
timeline_set :: proc(tl: Animation, targets: Anime_Targets, props: []Anime_Prop, at: Anime_Scalar = nil) -> bool {
	raw: Raw_Anime_Value
	buf: [32]u8
	targets := anime_selector(targets, buf[:])
	params := anime_params(props, {})
	return zgx_timeline_add(rawptr(tl), raw_data(targets), uint(len(targets)), params, anime_at(at, &raw), true, say_why, nil, nil)
}
// Calls `f` with `tl` as it passes `at`, with `context.user_ptr` set to
// `data` if given.
timeline_call :: proc(tl: Animation, f: proc(a: Animation), at: Anime_Scalar = nil, data: rawptr = nil) -> bool {
	raw: Raw_Anime_Value
	return zgx_timeline_call(rawptr(tl), anime_called, rawptr(f), data, anime_at(at, &raw))
}
// Names `at` in `tl`, for later positions ("name", "name+=100").
timeline_label :: proc(tl: Animation, name: string, at: Anime_Scalar = nil) -> bool {
	raw: Raw_Anime_Value
	return zgx_timeline_label(rawptr(tl), raw_data(name), uint(len(name)), anime_at(at, &raw))
}
// Plays `a` (an animation, timer or timeline) in `tl` at `at`.
timeline_sync :: proc(tl: Animation, a: Animation, at: Anime_Scalar = nil) -> bool {
	raw: Raw_Anime_Value
	return zgx_timeline_sync(rawptr(tl), rawptr(a), anime_at(at, &raw))
}
// Drops what `targets` names from `tl`.
timeline_remove :: proc(tl: Animation, targets: Anime_Targets) -> bool {
	buf: [32]u8
	targets := anime_selector(targets, buf[:])
	return zgx_timeline_remove(rawptr(tl), raw_data(targets), uint(len(targets)))
}
// Where `a`'s label `name` is (its `labels`).
animation_label :: proc(a: Animation, name: string) -> (at: f64, ok: bool) {
	at = zgx_animation_label(rawptr(a), raw_data(name), uint(len(name)))
	return at, !math.is_nan(at)
}

// The shown interface's anime engine (anime's `engine`): its speed (every
// animation's rate times it), frame rate (0: every display frame), whether
// times are seconds, its time, and pausing everything.
engine_speed :: proc() -> f64 {return zgx_anime_engine(0, 0)}
set_engine_speed :: proc(speed: f64) {zgx_anime_engine(1, speed)}
engine_fps :: proc() -> f64 {return zgx_anime_engine(2, 0)}
set_engine_fps :: proc(fps: f64) {zgx_anime_engine(3, fps)}
engine_in_seconds :: proc() -> bool {return zgx_anime_engine(4, 0) == 1}
set_engine_in_seconds :: proc(seconds: bool) {zgx_anime_engine(5, 1 if seconds else 0)}
engine_current_time :: proc() -> f64 {return zgx_anime_engine(6, 0)}
engine_paused :: proc() -> bool {return zgx_anime_engine(7, 0) == 1}
engine_pause :: proc() {zgx_anime_engine(8, 0)}
engine_resume :: proc() {zgx_anime_engine(9, 0)}

// anime's `utils` an app's elements need, and its arithmetic core:math
// lacks (`lerp`, `clamp`, `remap`, `to_radians` and its random numbers,
// core:math/rand's, are core's).

// `value` rounded to `decimals` (anime's `utils.round(value, decimals)`).
utils_round :: proc(value, decimals: f64) -> f64 {
	s := math.pow(10, decimals)
	return math.round(value * s) / s
}
// `value` at the nearest multiple of `step` (itself for no step).
utils_snap :: proc(value, step: f64) -> f64 {return math.round(value / step) * step if step > 0 else value}
// `value` wrapped into `min` up to `max`, as anime's `utils.wrap`.
utils_wrap :: proc(value, min, max: f64) -> f64 {
	r := max - min
	if r == 0 {return min}
	w := math.mod(value - min, r)
	return min + (w + r if w < 0 else w)
}
// `a` moved toward `b` over `dt` milliseconds at `factor` (anime's
// `utils.damp`): the same however the time is split into frames.
utils_damp :: proc(a, b, dt, factor: f64) -> f64 {return a + (b - a) * (1 - math.exp(-factor * dt / 1000))}

@(private)
Anime_Got :: struct {
	ctx:  runtime.Context,
	text: string,
}
@(private)
anime_got :: proc "c" (data, _: rawptr, at: [^]u8, n: uint) {
	into := (^Anime_Got)(data)
	context = into.ctx
	into.text = strings.clone(string(at[:n]))
}

// `property` of the first element `targets` names, as anime reads it: a
// number (angles in degrees) or a text (a colour, a value with a unit, in
// `allocator`); nil for none.
utils_get :: proc(targets, property: string, allocator := context.allocator) -> Anime_Scalar {
	into := Anime_Got{ctx = context}
	into.ctx.allocator = allocator
	num: f64
	switch zgx_anime_get(raw_data(targets), uint(len(targets)), raw_data(property), uint(len(property)), &num, anime_got, &into, nil) {
	case ANIME_NUM:
		return num
	case ANIME_TEXT:
		return into.text
	}
	return nil
}
// Stops every animation of what `targets` names.
utils_remove :: proc(targets: Anime_Targets) -> bool {
	buf: [32]u8
	targets := anime_selector(targets, buf[:])
	return zgx_anime_remove(raw_data(targets), uint(len(targets)))
}
// Gives back what animations set on what `targets` names (only `props`,
// if any are named): their own styles show again.
clean_inline_styles :: proc(targets: Anime_Targets, props: ..string) -> bool {
	buf: [32]u8
	targets := anime_selector(targets, buf[:])
	return anime_clean(raw_data(targets), uint(len(targets)), nil, props)
}
// As `clean_inline_styles`, for what `a` animates.
animation_clean_inline_styles :: proc(a: Animation, props: ..string) -> bool {
	return anime_clean(nil, 0, a, props)
}
@(private)
anime_clean :: proc(targets: [^]u8, n: uint, a: Animation, props: []string) -> bool {
	at := make([][^]u8, len(props), context.temp_allocator)
	lens := make([]uint, len(props), context.temp_allocator)
	for p, i in props {
		at[i] = raw_data(p)
		lens[i] = uint(len(p))
	}
	return zgx_anime_clean(targets, n, rawptr(a), raw_data(at), raw_data(lens), uint(len(props)))
}

// Scroll-linked animations (anime's `onScroll`): an animation whose
// `scroll` is set plays as `target` (its first element if none) travels
// through `container` (the target's nearest scroll container if none).
// Without `sync`, it plays as the target enters and, with `repeat`,
// reverses as it leaves; with it, its time follows the scroll: exactly
// (true), smoothed (a fraction of the way each frame, below 1) or eased (an
// ease's name). `enter` and `leave` are anime's thresholds: "<container
// edge> <target edge>", each "start", "center", "end", a percentage or
// points, with `+=`/`-=` offsets ("end start", "start end").
//
//	ui.animate("#card", {{"opacity", 1}}, {scroll = ui.on_scroll(sync = true)})
On_Scroll :: struct {
	container, target:                       string,
	enter, leave:                            string,
	sync:                                    Scroll_Sync,
	// Plays once (anime's `repeat = false`).
	once:                                    bool,
	on_enter, on_leave, on_update, on_sync:  proc(a: Animation),
	// Each handler runs with `context.user_ptr` set to it.
	data:                                    rawptr,
}
Scroll_Sync :: union {
	bool,
	f64,
	string,
}
on_scroll :: proc(
	container := "",
	target := "",
	enter := "",
	leave := "",
	sync: Scroll_Sync = nil,
	once := false,
	on_enter: proc(a: Animation) = nil,
	on_leave: proc(a: Animation) = nil,
	on_update: proc(a: Animation) = nil,
	on_sync: proc(a: Animation) = nil,
	data: rawptr = nil,
) -> On_Scroll {
	return {container, target, enter, leave, sync, once, on_enter, on_leave, on_update, on_sync, data}
}
@(private)
scroll_params :: proc(o: On_Scroll) -> rawptr {
	t := zgx_anime_table_new()
	if o.container != "" {anime_put(t, "container", anime_text(o.container))}
	if o.target != "" {anime_put(t, "target", anime_text(o.target))}
	if o.enter != "" {anime_put(t, "enter", anime_text(o.enter))}
	if o.leave != "" {anime_put(t, "leave", anime_text(o.leave))}
	switch v in o.sync {
	case bool:
		anime_put(t, "sync", {tag = 1, num = 1 if v else 0})
	case f64:
		anime_put(t, "sync", {tag = ANIME_NUM, num = v})
	case string:
		anime_put(t, "sync", anime_text(v))
	}
	if o.once {anime_put(t, "repeat", {tag = 1, num = 0})}
	callback :: proc(t: rawptr, name: string, f: proc(a: Animation), data: rawptr) {
		if f != nil {
			anime_put(t, name, {tag = ANIME_CALLBACK, ptr = rawptr(anime_called), data = rawptr(f), user = data})
		}
	}
	callback(t, "onEnter", o.on_enter, o.data)
	callback(t, "onLeave", o.on_leave, o.data)
	callback(t, "onUpdate", o.on_update, o.data)
	callback(t, "onSync", o.on_sync, o.data)
	return t
}

// Motion paths (anime's `svg.createMotionPath`): a path's `x`, `y` and
// `rotate` (its tangent's angle) as values an animation takes, run from its
// start to its end as the animation plays, and its length.
//
//	path, _ := ui.motion_path("M0 0 C50 -40 150 40 200 0")
//	ui.animate("#dot", {{"x", path.x}, {"y", path.y}, {"rotate", path.rotate}}, {duration = 800})
//	ui.release_motion_path(path)
Motion_Path :: struct {
	x, y, rotate: Path_Value,
	length:       f64,
}
// A value along a motion path: one of `Motion_Path`'s.
Path_Value :: struct {
	path: rawptr,
	axis: u32,
}
// The motion path of SVG path data `d` (M, L, H, V, C, S, Q, T, A, Z,
// absolute and relative): the app's until `ui.release_motion_path`
// (animations along it keep their own). Not ok, and why said, for data that
// isn't a path.
@(require_results)
motion_path :: proc(d: string) -> (path: Motion_Path, ok: bool) {
	raw := zgx_motion_path_new(raw_data(d), uint(len(d)), say_why, nil, nil)
	if raw == nil {return}
	return {x = {raw, 0}, y = {raw, 1}, rotate = {raw, 2}, length = zgx_motion_path_length(raw)}, true
}
release_motion_path :: proc(path: Motion_Path) {
	if path.x.path != nil {zgx_motion_path_release(path.x.path)}
}

// Draggables (anime's `createDraggable`): an element moved by the pointer,
// thrown on release with its speed onto a snap point, on a spring, all in
// Rust. Each axis drags unless `false`; a number snaps it to steps, a list
// to points (`snap` both). `container` keeps it within an element (a
// selector), or `bounds` within limits (top, right, bottom, left) of its
// translation; past them it moves `1 - container_friction` as far (0.8).
// 0 is anime's for the rest: drag speed 1, velocity multiplier 1, velocity
// at most 50 px/ms, release mass 1, stiffness 80, damping 20. Callbacks get
// the draggable, lent for the call.
//
//	d := ui.draggable("#knob", {x = ui.Drag_Snap(20), y = false, container = "#track"})
Draggable :: distinct rawptr
Draggable_Params :: struct {
	x, y, snap:                            Drag_Axis,
	container:                             string,
	bounds:                                Maybe([4]f64),
	container_padding:                     [4]f64,
	container_friction:                    Maybe(f64),
	drag_speed, velocity_multiplier:       f64,
	max_velocity, min_velocity:            f64,
	release_mass, release_stiffness:       f64,
	release_damping:                       f64,
	// Shows no grab and grabbing cursors.
	no_cursor:                             bool,
	on_grab, on_drag, on_update:           proc(d: Draggable),
	on_release, on_snap, on_settle:        proc(d: Draggable),
	// Each `on_` handler runs with `context.user_ptr` set to it.
	data:                                  rawptr,
}
// An axis: nil or true drags, false doesn't; snapped to steps or points.
Drag_Axis :: union {
	bool,
	Drag_Snap,
	[]f64,
}
Drag_Snap :: distinct f64

@(private)
drag_called :: proc "c" (d: rawptr, data, user: rawptr) {
	context = handler_context
	context.user_ptr = user if user != nil else context.user_ptr
	(cast(proc(d: Draggable))data)(Draggable(d))
}
@(private)
drag_axis :: proc(t: rawptr, key: string, a: Drag_Axis) {
	switch v in a {
	case bool:
		anime_put(t, key, {tag = 1, num = 1 if v else 0})
	case Drag_Snap:
		if key == "snap" {
			anime_put(t, key, {tag = ANIME_NUM, num = f64(v)})
		} else {
			axis := zgx_anime_table_new()
			anime_put(axis, "snap", {tag = ANIME_NUM, num = f64(v)})
			anime_put(t, key, {tag = ANIME_TABLE, ptr = axis})
		}
	case []f64:
		points := zgx_anime_table_new()
		for p in v {anime_put(points, "", {tag = ANIME_NUM, num = p})}
		if key == "snap" {
			anime_put(t, key, {tag = ANIME_TABLE, ptr = points})
		} else {
			axis := zgx_anime_table_new()
			anime_put(axis, "snap", {tag = ANIME_TABLE, ptr = points})
			anime_put(t, key, {tag = ANIME_TABLE, ptr = axis})
		}
	}
}
@(private)
drag_params :: proc(o: Draggable_Params) -> rawptr {
	t := zgx_anime_table_new()
	drag_axis(t, "x", o.x)
	drag_axis(t, "y", o.y)
	drag_axis(t, "snap", o.snap)
	if bounds, ok := o.bounds.?; ok {
		limits := zgx_anime_table_new()
		for b in bounds {anime_put(limits, "", {tag = ANIME_NUM, num = b})}
		anime_put(t, "container", {tag = ANIME_TABLE, ptr = limits})
	} else if o.container != "" {
		anime_put(t, "container", anime_text(o.container))
	}
	if o.container_padding != {} {
		padding := zgx_anime_table_new()
		for p in o.container_padding {anime_put(padding, "", {tag = ANIME_NUM, num = p})}
		anime_put(t, "containerPadding", {tag = ANIME_TABLE, ptr = padding})
	}
	if f, ok := o.container_friction.?; ok {anime_put(t, "containerFriction", {tag = ANIME_NUM, num = f})}
	number :: proc(t: rawptr, key: string, n: f64) {
		if n != 0 {anime_put(t, key, {tag = ANIME_NUM, num = n})}
	}
	number(t, "dragSpeed", o.drag_speed)
	number(t, "velocityMultiplier", o.velocity_multiplier)
	number(t, "maxVelocity", o.max_velocity)
	number(t, "minVelocity", o.min_velocity)
	number(t, "releaseMass", o.release_mass)
	number(t, "releaseStiffness", o.release_stiffness)
	number(t, "releaseDamping", o.release_damping)
	if o.no_cursor {anime_put(t, "cursor", {tag = 1, num = 0})}
	callback :: proc(t: rawptr, name: string, f: proc(d: Draggable), data: rawptr) {
		if f != nil {
			anime_put(t, name, {tag = ANIME_DRAG_FN, ptr = rawptr(drag_called), data = rawptr(f), user = data})
		}
	}
	callback(t, "onGrab", o.on_grab, o.data)
	callback(t, "onDrag", o.on_drag, o.data)
	callback(t, "onUpdate", o.on_update, o.data)
	callback(t, "onRelease", o.on_release, o.data)
	callback(t, "onSnap", o.on_snap, o.data)
	callback(t, "onSettle", o.on_settle, o.data)
	return t
}

// Makes the first element `target` names (`"#knob"`, `".card"`) draggable:
// the draggable, the app's until `ui.release_draggable` (it drags on
// without it). Nil, and why said, before an interface shows or for a
// parameter that isn't one.
@(require_results)
draggable :: proc(target: Anime_Targets, opts := Draggable_Params{}) -> Draggable {
	buf: [32]u8
	target := anime_selector(target, buf[:])
	return Draggable(zgx_anime_draggable(raw_data(target), uint(len(target)), drag_params(opts), say_why, nil, nil))
}
// Lets go of a draggable's handle: it drags on while the interface shows.
release_draggable :: proc(d: Draggable) {zgx_draggable_release(rawptr(d))}

@(private)
drag_do :: proc(d: Draggable, op: u32, arg: f64 = 0) -> f64 {return zgx_draggable_do(rawptr(d), op, arg)}

draggable_enable :: proc(d: Draggable) {drag_do(d, 0)}
draggable_disable :: proc(d: Draggable) {drag_do(d, 1)}
// Stops its throw where it is.
draggable_stop :: proc(d: Draggable) {drag_do(d, 2)}
// Back where it began, dragging on.
draggable_reset :: proc(d: Draggable) {drag_do(d, 3)}
// Back where it began, dragging no more.
draggable_revert :: proc(d: Draggable) {drag_do(d, 4)}
draggable_set_x :: proc(d: Draggable, x: f64) {drag_do(d, 5, x)}
draggable_set_y :: proc(d: Draggable, y: f64) {drag_do(d, 6, y)}
draggable_x :: proc(d: Draggable) -> f64 {return drag_do(d, 32)}
draggable_y :: proc(d: Draggable) -> f64 {return drag_do(d, 33)}
draggable_dragging :: proc(d: Draggable) -> bool {return drag_do(d, 34) != 0}
draggable_enabled :: proc(d: Draggable) -> bool {return drag_do(d, 35) != 0}
// How fast it moves, px/ms.
draggable_velocity :: proc(d: Draggable) -> f64 {return drag_do(d, 36)}
