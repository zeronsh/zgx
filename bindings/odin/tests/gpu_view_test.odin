// GPU views an app draws natively (`ui.gpu_view`): its commands show in the
// frame, and what it made with the device retires while the device lives
// (its renderer going, its view released), `free` after.
package zgx_test

import "core:testing"
import ui "lib:zgx"

@(private = "file")
Painted :: struct {
	paints, retires, frees: int,
	backend:                ui.Gpu_Backend,
	size:                   [2]u32,
	cleared:                bool,
	retired_texture:        rawptr,
}

@(private = "file")
green_view :: proc(_: ^ui.Video_Clock, data: rawptr) -> ui.Node {
	return ui.div({ui.w(40), ui.h(40), ui.bg(ui.rgb(0x000000)), ui.gpu_view((^ui.Gpu_View)(data), {ui.w(40), ui.h(40)})})
}

@(test)
a_gpu_view_shows_what_its_painter_draws_and_retires_as_its_renderer_goes :: proc(t: ^testing.T) {
	p: Painted
	v := ui.gpu_view_new(
		proc(f: ^ui.Gpu_Frame, data: rawptr) {
			p := (^Painted)(data)
			p.paints += 1
			p.backend, p.size = f.backend, {f.width, f.height}
			p.cleared = gpu_clear(f, 0, 1, 0)
		},
		proc(f: ^ui.Gpu_Frame, data: rawptr) {
			p := (^Painted)(data)
			p.retires += 1
			p.retired_texture = f.texture
		},
		proc(data: rawptr) {(^Painted)(data).frees += 1},
		&p,
	)
	testing.expect_value(t, ui.gpu_view_backend(v), ui.Gpu_Backend.None)
	s, err := ui.video_stage({width = 40, height = 40, fps = 30, scale = 1, background = 0x000000ff}, green_view, v)
	testing.expect_value(t, err, "")
	if s == nil {
		ui.release_gpu_view(v)
		return
	}
	w, h := ui.stage_pixel_size(s)
	pixels := make([]u8, w * h * 4)
	defer delete(pixels)
	ui.stage_settle(s)
	testing.expect_value(t, ui.stage_draw(s, pixels), "")
	testing.expect(t, p.paints >= 1, "painted")
	testing.expect_value(t, p.size, [2]u32{40, 40})
	testing.expect_value(t, ui.gpu_view_backend(v), p.backend)
	when ODIN_OS == .Darwin {
		testing.expect_value(t, p.backend, ui.Gpu_Backend.Metal)
		testing.expect(t, p.cleared, "cleared with Metal")
		greens := 0
		for i := 0; i + 3 < len(pixels); i += 4 {
			if pixels[i + 1] > 200 && pixels[i] < 60 && pixels[i + 2] < 60 {greens += 1}
		}
		testing.expect(t, greens > 1500, "its clear shows")
	}
	testing.expect_value(t, p.retires, 0)
	// Its renderer goes: what it made retires, while the app still holds it.
	ui.release_stage(s)
	testing.expect_value(t, p.retires, 1)
	testing.expect(t, p.retired_texture == nil, "no texture in a retire")
	testing.expect_value(t, p.frees, 0)
	// Released, with no box showing it: freed, once.
	ui.release_gpu_view(v)
	testing.expect_value(t, p.retires, 1)
	testing.expect_value(t, p.frees, 1)
}

@(test)
a_gpu_view_never_shown_is_freed_without_painting :: proc(t: ^testing.T) {
	p: Painted
	v := ui.gpu_view_new(proc(_: ^ui.Gpu_Frame, data: rawptr) {(^Painted)(data).paints += 1}, nil, proc(data: rawptr) {(^Painted)(data).frees += 1}, &p)
	ui.gpu_view_animate(v)
	ui.gpu_view_set_opaque(v)
	ui.gpu_view_invalidate(v)
	ui.release_gpu_view(v)
	testing.expect_value(t, p, Painted{frees = 1})
}
