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
call_done :: proc "c" (data, _: rawptr) {
	context = handler_context
	(cast(proc())data)()
}
// `state` run to `target` on a spring, a frame at a time in Rust: for a
// value something else also writes (a page a drag lets go). `done` as it
// rests. Stop it (`ui.spring_stop`) to let go of its handle.
spring_to :: proc(state: Num, target: f64, opts := Spring_To{}, done: proc() = nil) -> Spring_Run {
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
	return Spring_Run(zgx_spring_to(rawptr(state), target, &raw, call_done if done != nil else nil, rawptr(done), nil))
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

// An animation `ui.animate` made: the app's until `ui.release_animation`.
Animation :: distinct rawptr

// A property's value.
Anime_Value :: union {
	f64,
	string,
	[]Anime_Value,
	Tween,
	Per_Target,
}
// One tween of a property: where it goes (and from where), when and how.
// A duration or delay below 0 is the animation's.
Tween :: struct {
	to, from:        Anime_Scalar,
	duration, delay: f64,
	ease:            string,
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
// `loop` -1 repeats forever. Callbacks get the animation, lent for the
// call: `on_update` and `on_render` each frame it changes.
Animate :: struct {
	duration, delay:                        Anime_Value,
	ease:                                   string,
	loop:                                   int,
	loop_delay:                             f64,
	alternate, reversed:                    bool,
	paused:                                 bool,
	playback_rate, frame_rate:              f64,
	composition:                            string,
	id:                                     string,
	on_begin, on_complete, on_loop:         proc(a: Animation),
	on_pause, on_update, on_before_update:  proc(a: Animation),
	on_render:                              proc(a: Animation),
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
ANIME_TARGET_FN :: 7

@(private)
anime_called :: proc "c" (animation: rawptr, data, _: rawptr) {
	context = handler_context
	(cast(proc(a: Animation))data)(Animation(animation))
}
@(private)
anime_per_target :: proc "c" (index, count: u32, out: ^Raw_Anime_Value, data, user: rawptr) {
	context = handler_context
	f := cast(proc(index, count: int, data: rawptr) -> f64)data
	out^ = {tag = ANIME_NUM, num = f(int(index), int(count), user)}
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
		if e.duration >= 0 {anime_put(t, "duration", {tag = ANIME_NUM, num = e.duration})}
		if e.delay > 0 {anime_put(t, "delay", {tag = ANIME_NUM, num = e.delay})}
		if e.ease != "" {anime_put(t, "ease", anime_text(e.ease))}
		return {tag = ANIME_TABLE, ptr = t}
	case Per_Target:
		return {tag = ANIME_TARGET_FN, ptr = rawptr(anime_per_target), data = rawptr(e.f), user = e.data}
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
	callback :: proc(t: rawptr, name: string, f: proc(a: Animation)) {
		if f != nil {
			anime_put(t, name, {tag = ANIME_CALLBACK, ptr = rawptr(anime_called), data = rawptr(f)})
		}
	}
	callback(t, "onBegin", opts.on_begin)
	callback(t, "onComplete", opts.on_complete)
	callback(t, "onLoop", opts.on_loop)
	callback(t, "onPause", opts.on_pause)
	callback(t, "onUpdate", opts.on_update)
	callback(t, "onBeforeUpdate", opts.on_before_update)
	callback(t, "onRender", opts.on_render)
	return t
}

// Animates the elements `targets` names (`"#card"`, `".row"`, several
// comma-separated) by `props`: the animation, the app's until
// `ui.release_animation` (it plays on without it). Nil, and why said,
// before an interface shows or for a value that isn't one.
@(require_results)
animate :: proc(targets: string, props: []Anime_Prop, opts := Animate{}) -> Animation {
	return Animation(zgx_animate(raw_data(targets), uint(len(targets)), anime_params(props, opts), say_why, nil, nil))
}
// Sets `props` on the elements `targets` names now, taking each from any
// animation holding it (anime's `utils.set`).
set_now :: proc(targets: string, props: []Anime_Prop) -> bool {
	return zgx_anime_set(raw_data(targets), uint(len(targets)), anime_params(props, {}), say_why, nil, nil)
}
// Lets go of an animation's handle: it plays on while the interface shows.
release_animation :: proc(a: Animation) {zgx_animation_release(rawptr(a))}
// Calls `f` once `a` completes (at once if it has).
animation_then :: proc(a: Animation, f: proc(a: Animation)) {
	zgx_animation_then(rawptr(a), anime_called, rawptr(f), nil)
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
