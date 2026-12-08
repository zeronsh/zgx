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
