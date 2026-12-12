// Twins: a view built in Odin and the same view written in Luau draw the
// same pixels. Each is a composition 160 by 80 points at 2x, drawn at one
// frame of its virtual clock: the Odin one on a stage (`ui.video_stage`),
// the Luau one stilled from a script (`ui.render_still`), in one process,
// with the same fonts. The media, text and animation procs that have a Luau
// twin each draw here.
package zgx_test

import "core:fmt"
import "core:os"
import "core:strings"
import "core:sync"
import "core:testing"
import ui "lib:zgx"

@(private = "file")
TWIN_W :: 160
@(private = "file")
TWIN_H :: 80
@(private = "file")
TWIN_FPS :: 30

@(private = "file")
Twin :: struct {
	name:  string,
	frame: int,
	odin:  proc(_: ^ui.Video_Clock, _: rawptr) -> ui.Node,
	// The composition's `render`: a Luau function's body, returning the view.
	luau:  string,
}

// A white page the size of the composition, `child` on it.
@(private = "file")
page :: proc(child: ui.Node) -> ui.Node {
	return ui.div({ui.w(f32(TWIN_W)), ui.h(f32(TWIN_H)), ui.bg(ui.rgb(0xffffff)), child})
}

@(private = "file")
draw_linear :: proc(c: ui.Canvas, w, h: f32) {
	ui.canvas_rect(c, 0, 0, w, h, ui.linear(0, 0, w, 0, {ui.rgb(0x3b82f6), ui.rgb(0xef4444)}))
	ui.canvas_rect(c, 20, 20, 60, 40, ui.linear(20, 20, 20, 60, {ui.rgb(0xffffff), ui.rgba(0xffffff00)}, {0, 0.8}), 12)
}
@(private = "file")
draw_radial_conic :: proc(c: ui.Canvas, w, h: f32) {
	ui.canvas_circle(c, 40, 40, 34, ui.radial(40, 30, 34, {ui.rgb(0xfde68a), ui.rgb(0xd97706)}))
	ui.canvas_circle(c, 120, 40, 34, ui.conic(120, 40, {ui.rgb(0x22c55e), ui.rgb(0x3b82f6), ui.rgb(0xa855f7), ui.rgb(0x22c55e)}, angle = -90))
}
@(private = "file")
draw_paths :: proc(c: ui.Canvas, w, h: f32) {
	wave := ui.path()
	ui.path_move(wave, 0, 40)
	ui.path_cubic(wave, 30, 10, 60, 70, 90, 40)
	ui.path_cubic(wave, 120, 10, 150, 70, 160, 40)
	ui.canvas_stroke(c, wave, ui.rgb(0x0f172a), 3, {cap = .Round})
	ring := ui.path()
	ui.path_ellipse(ring, 50, 10, 60, 60)
	ui.path_ellipse(ring, 65, 25, 30, 30)
	ui.canvas_fill(c, ring, ui.rgba(0xef444499), even_odd = true)
	ui.canvas_line(c, 10, 70, 150, 70, ui.rgb(0x64748b), 2, {dash = {6, 4}})
}
@(private = "file")
draw_text :: proc(c: ui.Canvas, w, h: f32) {
	ui.canvas_text(c, "Welcome", w / 2, 20, {size = 24, align = .Center, color = ui.rgb(0x111827)})
	ui.canvas_text(c, "a line, wrapped to a width", 10, 50, {size = 12, width = 90, color = ui.rgb(0x2563eb)})
}

@(private = "file")
SVG :: `<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'><circle cx='12' cy='12' r='9' fill='none' stroke='#0ea5e9' stroke-width='2'/><path d='M7 12l3 3 7-7' fill='none' stroke='#16a34a' stroke-width='2' stroke-linecap='round'/></svg>`

@(private = "file")
TWINS := [?]Twin {
	{
		name = "canvas_linear",
		odin = proc(_: ^ui.Video_Clock, _: rawptr) -> ui.Node {
			return page(ui.canvas({ui.w(f32(TWIN_W)), ui.h(f32(TWIN_H)), ui.draw(draw_linear)}))
		},
		luau = `ui.canvas { w = 160, h = 80, draw = function(c, w, h)
			c:rect(0, 0, w, h, ui.linear(0, 0, w, 0, { "#3b82f6", "#ef4444" }))
			c:rect(20, 20, 60, 40, ui.linear(20, 20, 20, 60, { "#ffffff", "#ffffff00" }, { offsets = { 0, 0.8 } }), 12)
		end }`,
	},
	{
		name = "canvas_radial_conic",
		odin = proc(_: ^ui.Video_Clock, _: rawptr) -> ui.Node {
			return page(ui.canvas({ui.w(f32(TWIN_W)), ui.h(f32(TWIN_H)), ui.draw(draw_radial_conic)}))
		},
		luau = `ui.canvas { w = 160, h = 80, draw = function(c, w, h)
			c:circle(40, 40, 34, ui.radial(40, 30, 34, { "#fde68a", "#d97706" }))
			c:circle(120, 40, 34, ui.conic(120, 40, { "#22c55e", "#3b82f6", "#a855f7", "#22c55e" }, { angle = -90 }))
		end }`,
	},
	{
		name = "canvas_paths",
		odin = proc(_: ^ui.Video_Clock, _: rawptr) -> ui.Node {
			return page(ui.canvas({ui.w(f32(TWIN_W)), ui.h(f32(TWIN_H)), ui.draw(draw_paths)}))
		},
		luau = `ui.canvas { w = 160, h = 80, draw = function(c, w, h)
			local wave = ui.path():move(0, 40):cubic(30, 10, 60, 70, 90, 40):cubic(120, 10, 150, 70, 160, 40)
			c:stroke(wave, "#0f172a", 3, { cap = "round" })
			local ring = ui.path():ellipse(50, 10, 60, 60):ellipse(65, 25, 30, 30)
			c:fill(ring, "#ef444499", "evenodd")
			c:line(10, 70, 150, 70, "#64748b", 2, { dash = { 6, 4 } })
		end }`,
	},
	{
		name = "canvas_text",
		odin = proc(_: ^ui.Video_Clock, _: rawptr) -> ui.Node {
			return page(ui.canvas({ui.w(f32(TWIN_W)), ui.h(f32(TWIN_H)), ui.draw(draw_text)}))
		},
		luau = `ui.canvas { w = 160, h = 80, draw = function(c, w, h)
			c:text("Welcome", w / 2, 20, { size = 24, align = "center", color = "#111827" })
			c:text("a line, wrapped to a width", 10, 50, { size = 12, width = 90, color = "#2563eb" })
		end }`,
	},
	{
		name = "svg",
		odin = proc(_: ^ui.Video_Clock, _: rawptr) -> ui.Node {
			return page(ui.row({ui.gap(f32(8)), ui.svg({ui.svg_code(SVG), ui.w(f32(48)), ui.h(f32(48))}), ui.svg({ui.svg_code(SVG), ui.w(f32(24)), ui.h(f32(24)), ui.tint(ui.rgb(0x9333ea))})}))
		},
		luau = `ui.row { gap = 8,
			ui.svg { code = SVG, w = 48, h = 48 },
			ui.svg { code = SVG, w = 24, h = 24, tint = "#9333ea" },
		}`,
	},
	{
		name = "glass",
		odin = proc(_: ^ui.Video_Clock, _: rawptr) -> ui.Node {
			return ui.div({ui.w(f32(TWIN_W)), ui.h(f32(TWIN_H)), ui.bg(ui.rgb(0xf97316)), ui.p(f32(12)), ui.glass({ui.glass_radius(12), ui.tint(ui.rgba(0x3b82f640)), ui.p(f32(8)), ui.text({"on glass"})})})
		},
		luau = `ui.div { w = 160, h = 80, bg = "#f97316", p = 12,
			ui.glass { radius = 12, tint = "#3b82f640", p = 8, ui.text { "on glass" } },
		}`,
	},
	{
		name = "rich_spans",
		odin = proc(_: ^ui.Video_Clock, _: rawptr) -> ui.Node {
			return page(ui.rich({ui.w(f32(150)), ui.text_size(f32(14)), ui.span({"Bold ", ui.bold()}), ui.span({"red ", ui.color(ui.rgb(0xef4444))}), ui.span({"underlined", ui.underline()}), ui.span({" and italic", ui.italic()})}))
		},
		luau = `ui.rich { w = 150, text_size = 14,
			ui.span { "Bold ", bold = true },
			ui.span { "red ", color = "#ef4444" },
			ui.span { "underlined", underline = true },
			ui.span { " and italic", italic = true },
		}`,
	},
	{
		name = "markdown_view",
		odin = proc(_: ^ui.Video_Clock, _: rawptr) -> ui.Node {
			return page(ui.markdown_view({"# Title\n\n**bold**, *em* and `code`", ui.w(f32(150)), ui.text_size(f32(12))}))
		},
		luau = "ui.markdown_view { \"# Title\\n\\n**bold**, *em* and `code`\", w = 150, text_size = 12 }",
	},
	{
		name = "number_shortcut",
		odin = proc(_: ^ui.Video_Clock, _: rawptr) -> ui.Node {
			return page(ui.column({ui.text({ui.number(1234567.891, allocator = context.temp_allocator)}), ui.text({ui.shortcut_text("cmd+shift+k", context.temp_allocator)})}))
		},
		luau = `ui.column {
			ui.text { ui.number(1234567.891) },
			ui.text { ui.shortcut_text("cmd+shift+k") },
		}`,
	},
	{
		name = "loop",
		frame = 9,
		odin = proc(_: ^ui.Video_Clock, _: rawptr) -> ui.Node {
			return page(ui.div({ui.w(f32(40)), ui.h(f32(40)), ui.bg(ui.rgb(0x2563eb)), ui.animated(.Opacity, ui.loop(ms = 600, from = 0.2, to = 1))}))
		},
		luau = `ui.div { w = 40, h = 40, bg = "#2563eb", opacity = ui.loop { duration = 600, from = 0.2, to = 1 } }`,
	},
	{
		name = "loop_ease_colors",
		frame = 12,
		odin = proc(_: ^ui.Video_Clock, _: rawptr) -> ui.Node {
			return page(ui.div({ui.w(f32(60)), ui.h(f32(40)), ui.animated(.Bg, ui.loop(ms = 900, ease = "out(3)", yoyo = false, from = ui.rgb(0xef4444), to = ui.rgb(0x22c55e)))}))
		},
		luau = `ui.div { w = 60, h = 40, bg = ui.loop { duration = 900, ease = "out(3)", yoyo = false, from = "#ef4444", to = "#22c55e" } }`,
	},
	{
		name = "anime_animate",
		frame = 10,
		odin = proc(_: ^ui.Video_Clock, _: rawptr) -> ui.Node {
			return page(ui.div({ui.id("bar"), ui.w(f32(20)), ui.h(f32(20)), ui.bg(ui.rgb(0x7c3aed)), ui.on_mount(proc(_: ui.Event) -> bool {
				_ = ui.animate("#bar", {{"width", 140}}, {duration = 600, ease = "inOutSine"})
				return false
			})}))
		},
		luau = `(function()
			anime.animate("#bar", { width = 140, duration = 600, ease = "inOutSine" })
			return ui.div { id = "bar", w = 20, h = 20, bg = "#7c3aed" }
		end)()`,
	},
}

@(private = "file")
twin_script :: proc() -> string {
	b := strings.builder_make(context.temp_allocator)
	fmt.sbprintf(&b, "local video = require(\"@video\")\nlocal SVG = \"%s\"\nreturn video.compositions {{\n", SVG)
	for t in TWINS {
		fmt.sbprintf(&b, "\tvideo.composition {{ id = \"%s\", w = %d, h = %d, fps = %d, duration = 60,\n", t.name, TWIN_W, TWIN_H, TWIN_FPS)
		fmt.sbprintf(&b, "\t\trender = function() return ui.div {{ w = %d, h = %d, bg = \"#ffffff\", %s } end },\n", TWIN_W, TWIN_H, t.luau)
	}
	strings.write_string(&b, "}\n")
	return strings.to_string(b)
}

@(test)
odin_views_draw_as_their_luau_twins :: proc(t: ^testing.T) {
	tmp, _ := os.temp_directory(context.temp_allocator)
	dir := fmt.tprintf("%s/zgx-odin-twins-%d", strings.trim_right(tmp, "/"), sync.current_thread_id())
	script := fmt.tprintf("%s/app.luau", dir)
	_ = os.make_directory(dir)
	defer {
		os.remove(script)
		os.remove(dir)
	}
	_ = os.write_entire_file(script, transmute([]u8)twin_script())
	// Every twin compared, as drawn at 2x and with something on its page:
	// a stage or a still that drew nothing would match its twin's nothing.
	compared := 0
	for twin in TWINS {
		s, err := ui.video_stage({width = TWIN_W, height = TWIN_H, fps = TWIN_FPS, scale = 2, background = 0xffffffff}, twin.odin)
		testing.expectf(t, err == "", "%s: the Odin view's stage: %s", twin.name, err)
		if s == nil {continue}
		w, h := ui.stage_pixel_size(s)
		testing.expectf(t, w == 2 * TWIN_W && h == 2 * TWIN_H, "%s: the stage is %dx%d", twin.name, w, h)
		mine := make([]u8, w * h * 4, context.temp_allocator)
		if twin.frame > 0 {testing.expect_value(t, ui.stage_step_to(s, twin.frame), "")}
		testing.expect_value(t, ui.stage_draw(s, mine), "")
		// Gone before the still: a thread has one virtual clock at a time.
		ui.release_stage(s)
		still, serr := ui.render_still({script = dir, composition = twin.name, scale = 2}, twin.frame)
		testing.expectf(t, serr == "", "%s: the Luau twin: %s", twin.name, serr)
		if still == nil {continue}
		defer ui.release_still(still)
		theirs, tw, th := ui.still_pixels(still)
		testing.expectf(t, tw == w && th == h, "%s: %dx%d in Odin, %dx%d in Luau", twin.name, w, h, tw, th)
		if tw != w || th != h {continue}
		// Every pixel, each channel within one level.
		differ, worst, inked := 0, 0, 0
		for i in 0 ..< len(mine) {
			d := abs(int(mine[i]) - int(theirs[i]))
			worst = max(worst, d)
			if d > 1 {differ += 1}
			if i % 4 != 3 && mine[i] != 0xff {inked += 1}
		}
		testing.expectf(t, inked > 0, "%s: the page is blank", twin.name)
		testing.expectf(t, differ == 0, "%s: %d channels differ by more than 1 (by %d at most)", twin.name, differ, worst)
		compared += 1
	}
	testing.expect_value(t, compared, len(TWINS))
}
