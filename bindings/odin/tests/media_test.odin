// The media area: image, svg, canvas, glass, bitmaps, paths, brushes,
// shaders and pictures made with no window.
package zgx_test

import "core:fmt"
import "core:os"
import "core:path/filepath"
import "core:testing"
import ui "lib:zgx"

// A 30 by 20 chart: gradients, a stroked path, a shadowed circle, text.
chart :: proc(c: ui.Canvas, w, h: f32) {
	g := ui.linear(0, 0, w, 0, {ui.rgb(0x3b82f6), ui.rgb(0xef4444)})
	defer ui.release_brush(g)
	ui.canvas_rect(c, 0, 0, w, h, g, 4)
	// `radial` is a group (the brush, and the style of the name): named
	// arguments still reach the brush.
	glow := ui.radial(w / 2, h / 2, w / 2, {ui.rgba(0xffffff66), ui.rgba(0xffffff00)}, ry = h / 2)
	defer ui.release_brush(glow)
	ui.canvas_rect(c, 0, 0, w, h, glow, 4)
	line := ui.path()
	defer ui.release_path(line)
	ui.path_move(line, 2, h - 2)
	ui.path_quad(line, w / 2, 0, w - 2, h - 2)
	ui.canvas_stroke(c, line, ui.Color_Token.Accent, 2, {cap = .Round, draw = [2]f32{0, 0.5}})
	dot := ui.path()
	defer ui.release_path(dot)
	ui.path_ellipse(dot, 10, 6, 8, 8)
	ui.canvas_shadow(c, dot, y = 1, blur = 2)
	ui.canvas_fill(c, dot, ui.rgba(0xffffffcc))
	ui.canvas_text(c, "7", 20, 4, {size = 9, color = ui.rgb(0x000000)})
}

@(test)
render_canvas_makes_a_picture_file :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	png, why := ui.render_canvas(chart, {width = 30, height = 20, scale = 2})
	defer delete(png)
	testing.expectf(t, why == "", "made: %s", why)
	testing.expect(t, len(png) > 8 && string(png[1:4]) == "PNG")
	// Its pixels, back as a bitmap: 30 by 20 points at 2 pixels a point.
	b, bad := ui.decode_image(png)
	defer ui.release_bitmap(b)
	testing.expectf(t, b != nil, "decoded: %s", bad)
	w, hh := ui.bitmap_size(b)
	testing.expect_value(t, w, 60)
	testing.expect_value(t, hh, 40)
	jpeg, _ := ui.render_canvas(chart, {width = 30, height = 20, format = .Jpeg, background = ui.rgb(0xffffff)})
	defer delete(jpeg)
	testing.expect(t, len(jpeg) > 2 && jpeg[0] == 0xff && jpeg[1] == 0xd8)
	_, none := ui.render_canvas(chart, {})
	testing.expect(t, none != "")
	// Not a picture: nil, and why.
	junk, junk_why := ui.decode_image(transmute([]u8)string("not a picture"))
	testing.expect(t, junk == nil && junk_why != "")
	// Kept as a bitmap, to show: its pixels, no file.
	kept, kept_why := ui.render_canvas_bitmap(chart, {width = 30, height = 20, scale = 3})
	defer ui.release_bitmap(kept)
	testing.expectf(t, kept != nil, "kept: %s", kept_why)
	kw, kh := ui.bitmap_size(kept)
	testing.expect(t, kw == 90 && kh == 60)
	never, never_why := ui.render_canvas_bitmap(chart, {})
	testing.expect(t, never == nil && never_why != "")
}

Loaded :: struct {
	size:   [2]f32,
	loaded: int,
	failed: string,
}
loaded :: proc(l: ^Loaded, w, h: f32) {l.size, l.loaded = {w, h}, l.loaded + 1}
failed :: proc(l: ^Loaded, why: string) {l.failed = fmt.aprint(why)}
gone :: proc() -> ui.Node {return ui.text({"no picture"})}

@(test)
an_image_shows_its_file_or_its_fallback :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	png, _ := ui.render_canvas(chart, {width = 12, height = 9})
	defer delete(png)
	dir, _ := os.temp_directory(context.allocator)
	defer delete(dir)
	file, _ := filepath.join({dir, fmt.tprintf("zgx-media-test-%p.png", t)})
	defer delete(file)
	testing.expect(t, os.write_entire_file(file, png) == nil)
	defer os.remove(file)

	w, hh, ok := ui.image_size(file)
	testing.expect(t, ok && w == 12 && hh == 9)
	_, _, missing := ui.image_size("no/such/picture.png")
	testing.expect(t, !missing)

	shown, broken: Loaded
	defer delete(broken.failed)
	ui.mount(h, ui.column({
		ui.image({ui.src(file), ui.w(40), ui.on_load(loaded, &shown), ui.fallback(gone)}),
		ui.image({ui.src("no/such/picture.png"), ui.on_error(failed, &broken), ui.fallback(gone)}),
	}))
	ui.wait(h, 0)
	testing.expect_value(t, shown.loaded, 1)
	testing.expect_value(t, shown.size, [2]f32{12, 9})
	testing.expect(t, broken.failed != "")
	testing.expect(t, ui.has_text(h, "no picture"))
}

@(test)
an_image_shows_a_bitmap_and_a_state_of_a_path :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ring := ui.bitmap(8, 8, proc(x, y: int) -> f32 {return 1 if (x - 4) * (x - 4) + (y - 4) * (y - 4) < 9 else 0})
	testing.expect(t, ring != nil)
	w, hh := ui.bitmap_size(ring)
	testing.expect(t, w == 8 && hh == 8)
	pixels := [4 * 4]u8{}
	red := ui.bitmap_rgba(2, 2, pixels[:])
	testing.expect(t, red != nil)
	testing.expect(t, ui.bitmap_rgba(3, 3, pixels[:]) == nil)
	path := ui.state("no/such/picture.png")
	shown: Loaded
	ui.mount(h, ui.column({
		ui.image({ui.src(ring), ui.on_load(loaded, &shown), ui.dither(2), ui.transformation({1, 0, 0, -1, 0, 0})}),
		ui.image({ui.src(path), ui.fallback(gone)}),
		ui.column({ui.mask_by(ring, 40, 8), ui.mask_sweep(40, 0, 1200), ui.text({"shimmer"})}),
	}))
	// The views hold the bitmaps of their own.
	ui.release_bitmap(ring)
	ui.release_bitmap(red)
	ui.wait(h, 0)
	testing.expect_value(t, shown.size, [2]f32{8, 8})
	testing.expect(t, ui.has_text(h, "no picture") && ui.has_text(h, "shimmer"))
	ui.wait(h, 600)
	testing.expect(t, ui.has_text(h, "shimmer"))
}

Drawn :: struct {
	times: int,
	size:  [2]f32,
	items: [dynamic]u64,
}
draw_counted :: proc(d: ^Drawn, c: ui.Canvas, w, h: f32) {
	d.times += 1
	d.size = {w, h}
	chart(c, w, h)
}
draw_dot :: proc(c: ui.Canvas, item: ui.Row, w, h: f32) {
	ui.canvas_circle(c, f32(item.index) * 10, h / 2, 3, ui.Color_Token.Accent)
	append(&(cast(^Drawn)item.data).items, item.key)
}
dot_key :: proc(r: ui.Row) -> u64 {return u64(r.index) + 100}
canvas_pan :: proc() -> [3]f32 {return {4, 0, 2}}

@(test)
a_canvas_draws_its_size_and_its_items :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	drawn: Drawn
	defer delete(drawn.items)
	ui.mount(h, ui.column({
		ui.canvas({
			ui.w(120),
			ui.h(30),
			ui.draw(draw_counted, &drawn),
			ui.canvas_view(canvas_pan),
			ui.bg_grid(ui.Color_Token.Border, 12, lines = true),
			ui.each_item(3, draw_dot, dot_key, &drawn),
			ui.label("prices"),
		}),
		ui.text({"under"}),
	}))
	ui.wait(h, 0)
	testing.expect(t, drawn.times >= 1)
	testing.expect_value(t, drawn.size, [2]f32{120, 30})
	testing.expect_value(t, len(drawn.items), 3)
	if len(drawn.items) == 3 {
		testing.expect_value(t, drawn.items[2], 102)
	}
	r, ok := ui.headless_bounds(h, "under")
	testing.expect(t, ok && r[1] >= 30)
	w, hh := ui.canvas_measure_text("wide text", {size = 14})
	n, _ := ui.canvas_measure_text("w", {size = 14})
	testing.expect(t, w > n && n > 0 && hh > 10)
}

@(test)
an_svg_glass_and_shaders_mount :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	fill, why := ui.shader("fn fill(input: FillInput) -> vec4<f32> { return input.params[1]; }", 30)
	testing.expectf(t, fill != nil, "compiled: %s", why)
	defer ui.release_shader(fill)
	glow, layer_why := ui.layer_shader("fn layer(input: LayerInput) -> vec4<f32> { return input.color * input.params[0]; }")
	testing.expectf(t, glow != nil, "compiled: %s", layer_why)
	defer ui.release_shader(glow)
	broken, broken_why := ui.shader("fn nope(")
	testing.expect(t, broken == nil && broken_why != "")
	on := ui.state(true)
	ui.mount(h, ui.column({
		ui.svg({ui.svg_code(`<svg viewBox="0 0 10 10"><circle cx="5" cy="5" r="4"/></svg>`), ui.tint(ui.Color_Token.Accent), ui.w(16), ui.h(16)}),
		ui.svg({ui.svg_code(`<svg viewBox="0 0 10 10"><rect width="10" height="10"/></svg>`), ui.tint_current()}),
		ui.glass({ui.glass_clear(), ui.glass_radius(12), ui.glass_corners(4, 4, 12, 12), ui.tint(ui.rgba(0x3b82f640)), ui.text({"on glass"})}),
		ui.column({
			ui.bg_shader(fill),
			ui.shader_param(1, ui.Color_Token.Accent),
			ui.shader_param(0, [4]f32{1, 2, 3, 4}),
			ui.shader_clock(),
			ui.text({"shaded"}),
		}),
		ui.column({
			ui.layer_shader(glow),
			ui.layer_param(0, ui.rgb(0xffffff)),
			ui.layer_bleed(8),
			ui.layer_reach(4),
			ui.layer_on(on),
			ui.hollow(),
			ui.pixel_snap(),
			ui.text({"glowing"}),
		}),
	}))
	testing.expect(t, ui.has_text(h, "on glass") && ui.has_text(h, "shaded") && ui.has_text(h, "glowing"))
	ui.set(on, false)
	ui.wait(h, 100)
	testing.expect(t, ui.has_text(h, "glowing"))
}

// A GIF one pixel square, two frames (black, white) a tenth of a second
// each, looping.
two_frames := [?]u8 {
	'G', 'I', 'F', '8', '9', 'a', 1, 0, 1, 0, 0x80, 0, 0, 0, 0, 0, 0xff, 0xff, 0xff,
	0x21, 0xff, 11, 'N', 'E', 'T', 'S', 'C', 'A', 'P', 'E', '2', '.', '0', 3, 1, 0, 0, 0,
	0x21, 0xf9, 4, 0, 10, 0, 0, 0, 0x2c, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, 0x44, 1, 0,
	0x21, 0xf9, 4, 0, 10, 0, 0, 0, 0x2c, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, 0x4c, 1, 0,
	0x3b,
}

@(test)
an_animated_picture_plays_as_its_state_says :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	gif, why := ui.decode_image(two_frames[:])
	testing.expectf(t, gif != nil, "decoded: %s", why)
	defer ui.release_bitmap(gif)
	w, hh := ui.bitmap_size(gif)
	testing.expect(t, w == 1 && hh == 1)
	on := ui.state(false)
	ui.mount(h, ui.column({ui.image({ui.src(gif), ui.playing(on), ui.w(10), ui.h(10)}), ui.image({ui.src(gif)}), ui.text({"after"})}))
	ui.set(on, true)
	ui.wait(h, 250)
	testing.expect(t, ui.has_text(h, "after"))
}

// Two squares, one appended to the other, both moved 10 across.
moved_squares :: proc(c: ui.Canvas, w, h: f32) {
	square := ui.path()
	defer ui.release_path(square)
	ui.path_rect(square, 0, 0, 10, 10)
	both := ui.path()
	defer ui.release_path(both)
	ui.path_rect(both, 20, 0, 10, 10)
	ui.path_append(both, square)
	ui.path_transform(both, {1, 0, 0, 1, 10, 0})
	ui.canvas_fill(c, both, ui.rgb(0x000000))
}
RED_TO_BLUE :: [3]ui.Rgba{{0xff0000ff}, {0xff0000ff}, {0x0000ffff}}
// Red until 0.9 along, then blue.
red_late :: proc(c: ui.Canvas, w, h: f32) {
	colors := RED_TO_BLUE
	g := ui.linear(0, 0, w, 0, colors[:], offsets = {0, 0.9, 1})
	defer ui.release_brush(g)
	ui.canvas_rect(c, 0, 0, w, h, g)
}
// The same colours, spread evenly.
red_even :: proc(c: ui.Canvas, w, h: f32) {
	colors := RED_TO_BLUE
	g := ui.linear(0, 0, w, 0, colors[:])
	defer ui.release_brush(g)
	ui.canvas_rect(c, 0, 0, w, h, g)
}
// The least red of each column of what `draw` draws, 40 by 10 on white.
reds :: proc(t: ^testing.T, draw: proc(c: ui.Canvas, w, h: f32)) -> (row: [40]u8) {
	b, why := ui.render_canvas_bitmap(draw, {width = 40, height = 10, background = ui.rgb(0xffffff)})
	defer ui.release_bitmap(b)
	testing.expectf(t, b != nil, "drawn: %s", why)
	pixels := ui.bitmap_pixels(b)
	defer delete(pixels)
	w, hh := ui.bitmap_size(b)
	testing.expect(t, w == 40 && hh == 10 && len(pixels) == 40 * 10 * 4)
	row = 255
	for y in 0 ..< hh {
		for x in 0 ..< w {row[x] = min(row[x], pixels[(y * w + x) * 4])}
	}
	return
}

@(test)
paths_append_and_transform_gradients_take_offsets_and_bitmaps_give_pixels :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	// Both squares, at 10 and 30 across.
	moved := reds(t, moved_squares)
	for inked, x in ([4]bool{false, true, false, true}) {
		testing.expectf(t, (moved[5 + x * 10] < 128) == inked, "x = %d: %d", 5 + x * 10, moved[5 + x * 10])
	}
	// Three quarters along: red still, or half way to blue.
	late, even := reds(t, red_late), reds(t, red_even)
	testing.expectf(t, late[30] > 240, "late: %d", late[30])
	testing.expectf(t, even[30] < 200, "even: %d", even[30])
	// Offsets not one a colour leave them spread evenly.
	colors := RED_TO_BLUE
	wrong := ui.linear(0, 0, 1, 0, colors[:], offsets = {0, 1})
	defer ui.release_brush(wrong)
	testing.expect(t, wrong != nil)
	// A bitmap's pixels, as made.
	made := [8]u8{10, 20, 30, 255, 40, 50, 60, 255}
	b := ui.bitmap_rgba(2, 1, made[:])
	defer ui.release_bitmap(b)
	got := ui.bitmap_pixels(b)
	defer delete(got)
	testing.expect(t, len(got) == 8 && got[0] == 10 && got[6] == 60)
}

@(test)
a_layer_shader_reads_passes_pictures_and_tagged_boxes :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	dot := [4]u8{255, 255, 255, 255}
	picture := ui.bitmap_rgba(1, 1, dot[:])
	defer ui.release_bitmap(picture)
	trail, why := ui.layer_shader_with(
		"fn layer(input: LayerInput) -> vec4<f32> { return zgx_state(input.p / input.size) * zgx_dot(vec2<f32>(0.5)); }",
		{
			passes = {
				{
					name = "state",
					shader = "fn run(input: PassInput) -> vec4<f32> { return zgx_state(input.uv); }",
					size = {8, 8},
					format = .Rgba16_Float,
					feedback = true,
					steps = 2,
				},
			},
			images = {{"dot", picture}},
			geometry = "cards",
		},
	)
	testing.expectf(t, trail != nil, "compiled: %s", why)
	defer ui.release_shader(trail)
	broken, broken_why := ui.layer_shader_with(
		"fn layer(input: LayerInput) -> vec4<f32> { return input.color; }",
		{passes = {{name = "broken", shader = "fn run(input: PassInput) -> vec4<f32> { return nope; }"}}},
	)
	testing.expectf(t, broken == nil && broken_why != "", "%v %s", broken, broken_why)
	nameless, nameless_why := ui.layer_shader_with("fn layer(input: LayerInput) -> vec4<f32> { return input.color; }", {passes = {{shader = "x"}}})
	testing.expect(t, nameless == nil && nameless_why != "")
	ui.mount(h, ui.column({
		ui.column({ui.layer_shader(trail), ui.w(40), ui.h(20), ui.text({"trailed"})}),
		ui.column({ui.geometry("cards"), ui.w(30), ui.h(10), ui.rounded(4)}),
	}))
	ui.wait(h, 50)
	testing.expect(t, ui.has_text(h, "trailed"))
}

@(private = "file")
Tinted :: struct {
	tint:  ui.Int,
	round: ui.Num,
}
@(private = "file", thread_local)
tinted: Tinted
@(private = "file")
tinted_view :: proc(_: ^ui.Video_Clock, _: rawptr) -> ui.Node {
	tinted.tint = ui.state(int(0xff0000ff))
	tinted.round = ui.state(f64(0))
	corners :: proc(_: rawptr) -> ui.Prop {
		r := f32(ui.get(tinted.round))
		return ui.glass_corners(r, r, r, r)
	}
	return ui.row({
		ui.w(200),
		ui.h(100),
		ui.bg(ui.rgb(0x000000)),
		ui.glass({ui.w(100), ui.h(100), ui.tint(tinted.tint), ui.glass_corners(corners)}),
	})
}
@(private = "file")
pixel_at :: proc(pixels: []u8, w, x, y: int) -> [4]u8 {
	i := (y * w + x) * 4
	return {pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]}
}

// A glass's tint followed from a state, and its corners from a proc
// reading one (the drawn glass: none of the system's in a stage).
@(test)
a_glass_follows_its_tint_and_corners :: proc(t: ^testing.T) {
	tinted = {}
	s, err := ui.video_stage({width = 200, height = 100, fps = 30, scale = 1, background = 0x000000ff}, tinted_view)
	testing.expect_value(t, err, "")
	if s == nil {return}
	defer ui.release_stage(s)
	w, h := ui.stage_pixel_size(s)
	pixels := make([]u8, w * h * 4)
	defer delete(pixels)
	red :: proc(p: [4]u8) -> bool {return p.r > 150 && p.g < 80 && p.b < 80}
	blue :: proc(p: [4]u8) -> bool {return p.b > 150 && p.r < 80 && p.g < 80}
	draw :: proc(t: ^testing.T, s: ^ui.Video_Stage, pixels: []u8) {
		ui.stage_settle(s)
		testing.expect_value(t, ui.stage_draw(s, pixels), "")
	}
	draw(t, s, pixels)
	testing.expectf(t, red(pixel_at(pixels, w, 50, 50)), "the glass red: %v", pixel_at(pixels, w, 50, 50))
	testing.expectf(t, red(pixel_at(pixels, w, 1, 1)), "square: %v", pixel_at(pixels, w, 1, 1))
	ui.set(tinted.tint, int(0x0000ffff))
	ui.set(tinted.round, 40)
	draw(t, s, pixels)
	testing.expectf(t, blue(pixel_at(pixels, w, 50, 50)), "the glass blue: %v", pixel_at(pixels, w, 50, 50))
	// Rounded: its corner shows what is behind.
	testing.expectf(t, !blue(pixel_at(pixels, w, 1, 1)), "rounded: %v", pixel_at(pixels, w, 1, 1))
}
