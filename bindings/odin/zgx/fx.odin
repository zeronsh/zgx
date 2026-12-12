package zgx

// Ready-made effects (zgx-fx's; Luau's `require("fx")`): glows, ripples,
// lenses, fills and more, made by name as the Luau module names them,
// from a preset, with parameters by name over it.
//
//     glow, _ := ui.fx_make("glow", "neon", {"radius", f32(12)})
//     defer ui.release_fx(glow)
//     ui.div({ui.w(200), ui.h(80), ui.fx(glow)})
//
// What moves steps on the window's frame clock with no app code, and only
// while its element shows; under reduced motion each holds a calm pose.

import "base:runtime"
import "core:strings"

// An effect: the caller's until `release_fx`, each element drawing it
// holding its own (sharing a one-shot's shots: `fx_fire` fires theirs).
Fx :: distinct rawptr
// How an effect draws: through its element's layer (painting past its
// box, reading what's behind it), or as its background.
Fx_Kind :: enum u32 {
	Layer,
	Fill,
}
// A parameter's value: a number, a colour, one of a choice by name, or
// yes or no.
Fx_Value :: union {
	f32,
	Rgba,
	string,
	bool,
}
// A parameter by name (`{"radius", f32(12)}`).
Fx_Field :: struct {
	name:  string,
	value: Fx_Value,
}
// What an effect is, as it is now (`fx_info`).
Fx_Info :: struct {
	kind:                      Fx_Kind,
	bleed, reach, frost, rate: f32,
	animated, idle, one_shot:  bool,
}
// How many of a one-shot's shots are alive at once.
FX_SHOTS :: 3
// How long the oldest takes to leave for a new one, in seconds.
FX_FADE :: f32(0.16)

@(private)
Raw_Fx_Field :: struct {
	name:     [^]u8,
	name_len: uint,
	kind:     u32,
	number:   f32,
	rgba:     u32,
	text:     [^]u8,
	text_len: uint,
}

// The effect `name` (`"glow"`), from `preset` if one's named, with
// `fields` set over that; nil, and why, if any is wrong.
fx_make :: proc(name: string, preset := "", fields: ..Fx_Field) -> (fx: Fx, why: string) {
	raw := make([]Raw_Fx_Field, len(fields), context.temp_allocator)
	for f, i in fields {
		r := &raw[i]
		r.name, r.name_len = raw_data(f.name), uint(len(f.name))
		switch v in f.value {
		case f32:
			r.kind, r.number = 0, v
		case Rgba:
			r.kind, r.rgba = 1, v.rgba
		case string:
			r.kind, r.text, r.text_len = 2, raw_data(v), uint(len(v))
		case bool:
			r.kind, r.number = 3, v ? 1 : 0
		}
	}
	fx = Fx(zgx_fx_new(raw_data(name), uint(len(name)), raw_data(preset), uint(len(preset)), raw_data(raw), uint(len(raw)), keep_why, &why, nil))
	return
}
// Lets go of the caller's effect.
release_fx :: proc(fx: Fx) {zgx_fx_release(rawptr(fx))}
// Fires a one-shot effect at `x`, `y` (points from its box's top left):
// it overlaps those alive. Nothing on one that isn't.
fx_fire :: proc(fx: Fx, x, y: f32) {zgx_fx_fire(rawptr(fx), x, y)}
// What `fx` is, as it is now.
fx_info :: proc(fx: Fx) -> (info: Fx_Info) {
	zgx_fx_info(rawptr(fx), &info)
	return
}
@(private)
Fx_Texts :: struct {
	texts:     [2]string,
	n:         int,
	allocator: runtime.Allocator,
}
@(private)
keep_text :: proc "c" (data, _: rawptr, at: [^]u8, len: uint) {
	context = handler_context
	t := cast(^Fx_Texts)data
	if t.n < 2 {
		t.texts[t.n] = strings.clone(string(at[:len]), t.allocator)
		t.n += 1
	}
}
// `fx`'s name and its shader's WGSL source, in `allocator`.
fx_source :: proc(fx: Fx, allocator := context.temp_allocator) -> (name, source: string) {
	t := Fx_Texts{allocator = allocator}
	zgx_fx_source(rawptr(fx), keep_text, &t, nil)
	return t.texts[0], t.texts[1]
}
// Every effect's name, as `fx_make` takes it, in `allocator`.
fx_names :: proc(allocator := context.temp_allocator) -> []string {
	names := make([dynamic]string, allocator)
	for at: uint = 0;; at += 1 {
		t := Fx_Texts{allocator = allocator}
		if !zgx_fx_name(at, keep_text, &t, nil) {
			break
		}
		append(&names, t.texts[0])
	}
	return names[:]
}

fx_prop :: proc(fx: Fx) -> Prop {return handle_prop(EXTRA_FX, rawptr(fx))}
@(private)
call_fx :: proc "c" (data, _: rawptr) -> rawptr {
	context = handler_context
	return rawptr((cast(proc() -> Fx)data)())
}
// The effect `f` makes, made again as the states it reads change (an
// effect's intensity following a hover). The effect it returns is the
// element's: a new one each time (`fx_make`), not one kept. It stays an
// effect of one kind: a fill's shader is the first's.
fx_with :: proc(f: proc() -> Fx) -> Prop {
	return {prop = EXTRA_FX, tag = TAG_FN, a = u64(uintptr(rawptr(call_fx))), b = u64(uintptr(rawptr(f)))}
}
// An element drawing a ready-made effect, over it as it's styled:
// `ui.fx(glow)`, or `ui.fx(proc() -> ui.Fx {…})` made again as what it
// reads changes.
fx :: proc {
	fx_prop,
	fx_with,
}
