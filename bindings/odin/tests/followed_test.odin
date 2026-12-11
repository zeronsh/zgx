// Styles that follow states: given a state (or a proc reading states) in
// place of a value, restyled in place as they change.
package zgx_test

import "core:testing"
import ui "lib:zgx"

@(private = "file")
width_of :: proc(t: ^testing.T, h: ui.Headless, s: string) -> f32 {
	r, ok := ui.headless_bounds(h, s, 1)
	testing.expect(t, ok, s)
	return r[2]
}

@(test)
a_style_given_a_state_follows_it :: proc(t: ^testing.T) {
	h := ui.headless(400, 300)
	defer ui.destroy(h)
	width := ui.state(f64(120))
	full := ui.state(false)
	cell := ui.state("1")
	ui.mount(h, ui.column({
		ui.w(400),
		ui.column({ui.w(width), "sized"}),
		ui.row({ui.w(300), ui.column({ui.w_full(full), "wide"})}),
		ui.grid({ui.w(300), ui.cols("100px 100px 100px"), ui.row({ui.grid_column(cell), "placed"})}),
	}))
	testing.expect_value(t, width_of(t, h, "sized"), 120)
	testing.expect(t, width_of(t, h, "wide") < 300, "its content's width")
	first, _ := ui.headless_bounds(h, "placed", 1)
	testing.expect_value(t, first[0], 0)
	// A number, a switch and a text change: each restyles in place.
	ui.set(width, 200)
	ui.set(full, true)
	ui.set(cell, "3")
	ui.wait(h, 0)
	testing.expect_value(t, width_of(t, h, "sized"), 200)
	testing.expect_value(t, width_of(t, h, "wide"), 300)
	third, _ := ui.headless_bounds(h, "placed", 1)
	testing.expect_value(t, third[0], 200)
}

@(private = "file")
Padded :: struct {
	pad: ui.Num,
}
@(private = "file")
padding_of :: proc(data: rawptr) -> ui.Prop {
	return ui.p(f32(ui.get((cast(^Padded)data).pad)))
}

@(test)
a_style_a_proc_gives_follows_what_it_reads :: proc(t: ^testing.T) {
	h := ui.headless(400, 300)
	defer ui.destroy(h)
	padded := Padded{ui.state(f64(4))}
	shift := ui.state(f64(0))
	ui.mount(h, ui.column({
		// A transform's part followed with another given: both kept.
		ui.column({ui.w(100), ui.x(shift), ui.y(6), "moved"}),
		ui.column({ui.w(200), ui.reactive_style(padding_of, &padded), "inner"}),
	}))
	at, ok := ui.headless_bounds(h, "inner")
	testing.expect(t, ok && at[0] == 4, "4 in")
	moved, _ := ui.headless_bounds(h, "moved", 1)
	ui.set(padded.pad, 16)
	ui.set(shift, 30)
	ui.wait(h, 0)
	at, ok = ui.headless_bounds(h, "inner")
	testing.expect(t, ok && at[0] == 16, "16 in")
	now, _ := ui.headless_bounds(h, "moved", 1)
	testing.expect_value(t, now[0] - moved[0], 30)
	testing.expect_value(t, now[1], moved[1])
}

@(private = "file")
Swatch :: struct {
	shade:  ui.Int,
	radius: ui.Num,
}
@(private = "file")
swatch: Swatch
@(private = "file")
corners_of :: proc(_: rawptr) -> ui.Prop {
	r := f32(ui.get(swatch.radius))
	return ui.corners(r, r, r, r)
}
@(private = "file")
swatch_view :: proc(_: ^ui.Video_Clock, _: rawptr) -> ui.Node {
	swatch.shade = ui.state(0xff0000ff)
	swatch.radius = ui.state(f64(0))
	return ui.column({ui.w(40), ui.h(40), ui.bg(ui.rgb(0x000000)), ui.column({ui.w(40), ui.h(40), ui.bg(swatch.shade), ui.reactive_style(corners_of)})})
}
@(private = "file")
reds :: proc(pixels: []u8) -> (n: int) {
	for i := 0; i + 3 < len(pixels); i += 4 {
		if pixels[i] > 200 && pixels[i + 1] < 60 && pixels[i + 2] < 60 {n += 1}
	}
	return
}
@(private = "file")
greens :: proc(pixels: []u8) -> (n: int) {
	for i := 0; i + 3 < len(pixels); i += 4 {
		if pixels[i + 1] > 200 && pixels[i] < 60 && pixels[i + 2] < 60 {n += 1}
	}
	return
}

@(test)
a_colour_and_corners_follow_their_states_as_drawn :: proc(t: ^testing.T) {
	s, err := ui.video_stage({width = 40, height = 40, fps = 30, scale = 1, background = 0x000000ff}, swatch_view)
	testing.expect_value(t, err, "")
	if s == nil {return}
	defer ui.release_stage(s)
	w, h := ui.stage_pixel_size(s)
	pixels := make([]u8, w * h * 4)
	defer delete(pixels)
	draw :: proc(t: ^testing.T, s: ^ui.Video_Stage, pixels: []u8) {
		ui.stage_settle(s)
		testing.expect_value(t, ui.stage_draw(s, pixels), "")
	}
	draw(t, s, pixels)
	testing.expect(t, reds(pixels) > 1500, "square, red")
	full := reds(pixels)
	// Rounded: its corners go.
	ui.set(swatch.radius, 20)
	draw(t, s, pixels)
	testing.expect(t, reds(pixels) < full - 200, "rounded")
	// Green, then none.
	ui.set(swatch.shade, 0x00ff00ff)
	draw(t, s, pixels)
	testing.expect_value(t, reds(pixels), 0)
	testing.expect(t, greens(pixels) > 1000, "green")
	ui.set(swatch.shade, -1)
	draw(t, s, pixels)
	testing.expect_value(t, greens(pixels), 0)
}
