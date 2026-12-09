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
	modifier:                               Modifier,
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
ANIME_NUM_FN :: 6
@(private)
ANIME_TARGET_FN :: 7
@(private)
ANIME_STAGGER :: 8
@(private)
ANIME_ROUND :: 9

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
		if e.duration >= 0 {anime_put(t, "duration", {tag = ANIME_NUM, num = e.duration})}
		if e.delay > 0 {anime_put(t, "delay", {tag = ANIME_NUM, num = e.delay})}
		if e.ease != "" {anime_put(t, "ease", anime_text(e.ease))}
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
	if opts.modifier != nil {anime_put(t, "modifier", anime_modifier(opts.modifier))}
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
// takes the name itself too.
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
	targets: string,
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
// `a`'s property `name` now, of its first target (as `ui.anime_get`).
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
// Calls `f` with `s`, the animations it makes `s`'s: false before an
// interface shows.
scope_add :: proc(s: Scope, f: proc(s: Scope)) -> bool {
	called :: proc "c" (scope, data, _: rawptr) {
		context = handler_context
		(cast(proc(s: Scope))data)(Scope(scope))
	}
	return zgx_scope_add(rawptr(s), called, rawptr(f), nil)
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
// Adds an animation of what `targets` names to `tl`: false for no timeline.
timeline_add :: proc(tl: Animation, targets: string, props: []Anime_Prop, opts := Animate{}, at: Anime_Scalar = nil) -> bool {
	raw: Raw_Anime_Value
	params := anime_params(props, opts)
	return zgx_timeline_add(rawptr(tl), raw_data(targets), uint(len(targets)), params, anime_at(at, &raw), false, say_why, nil, nil)
}
// Adds a timer of `opts` to `tl`.
timeline_add_timer :: proc(tl: Animation, opts: Animate, at: Anime_Scalar = nil) -> bool {
	raw: Raw_Anime_Value
	return zgx_timeline_add(rawptr(tl), nil, 0, anime_params(nil, opts), anime_at(at, &raw), false, say_why, nil, nil)
}
// Sets `props` on what `targets` names as `tl` passes `at`.
timeline_set :: proc(tl: Animation, targets: string, props: []Anime_Prop, at: Anime_Scalar = nil) -> bool {
	raw: Raw_Anime_Value
	params := anime_params(props, {})
	return zgx_timeline_add(rawptr(tl), raw_data(targets), uint(len(targets)), params, anime_at(at, &raw), true, say_why, nil, nil)
}
// Calls `f` with `tl` as it passes `at`.
timeline_call :: proc(tl: Animation, f: proc(a: Animation), at: Anime_Scalar = nil) -> bool {
	raw: Raw_Anime_Value
	return zgx_timeline_call(rawptr(tl), anime_called, rawptr(f), nil, anime_at(at, &raw))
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
timeline_remove :: proc(tl: Animation, targets: string) -> bool {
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
anime_speed :: proc() -> f64 {return zgx_anime_engine(0, 0)}
set_anime_speed :: proc(speed: f64) {zgx_anime_engine(1, speed)}
anime_fps :: proc() -> f64 {return zgx_anime_engine(2, 0)}
set_anime_fps :: proc(fps: f64) {zgx_anime_engine(3, fps)}
anime_in_seconds :: proc() -> bool {return zgx_anime_engine(4, 0) == 1}
set_anime_in_seconds :: proc(seconds: bool) {zgx_anime_engine(5, 1 if seconds else 0)}
anime_time :: proc() -> f64 {return zgx_anime_engine(6, 0)}
anime_paused :: proc() -> bool {return zgx_anime_engine(7, 0) == 1}
anime_pause :: proc() {zgx_anime_engine(8, 0)}
anime_resume :: proc() {zgx_anime_engine(9, 0)}

// anime's `utils` an app's elements need (the arithmetic, `lerp`, `clamp`,
// `remap` and the rest, is core:math's).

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
anime_get :: proc(targets, property: string, allocator := context.allocator) -> Anime_Scalar {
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
anime_remove :: proc(targets: string) -> bool {return zgx_anime_remove(raw_data(targets), uint(len(targets)))}
// Gives back what animations set on what `targets` names (only `props`,
// if any are named): their own styles show again.
clean_inline_styles :: proc(targets: string, props: ..string) -> bool {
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
