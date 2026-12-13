// anime's draggables, scroll-linked animations and motion paths, for an
// app: run in Rust, the app hearing only its callbacks.
package zgx_test

import "core:math"
import "core:testing"
import ui "lib:zgx"

Drag_Seen :: struct {
	grabbed, released, settled: int,
	last:                       ui.Draggable,
}
drag_seen: Drag_Seen
drag_grabbed :: proc(d: ui.Draggable) {drag_seen.grabbed += 1; drag_seen.last = d}
drag_released :: proc(d: ui.Draggable) {drag_seen.released += 1}
drag_settled :: proc(d: ui.Draggable) {drag_seen.settled += 1}

@(test)
a_draggable_follows_the_pointer_and_lands_on_a_step :: proc(t: ^testing.T) {
	drag_seen = {}
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.row({
		ui.column({ui.id("knob"), ui.w(40), ui.h(20), ui.text({"knob"})}),
		ui.column({ui.w(150), ui.h(20)}),
		ui.text({"there"}),
	}))
	// Thrown with no speed, it lands where it's let go, on a step of 20.
	d := ui.draggable("#knob", {
		x = ui.Drag_Snap(20),
		y = false,
		max_velocity = 1e-9,
		on_grab = drag_grabbed,
		on_release = drag_released,
		on_settle = drag_settled,
	})
	testing.expect(t, d != nil)
	ui.wait(h, 20)
	from, _ := ui.headless_bounds(h, "knob")
	to, _ := ui.headless_bounds(h, "there")
	dx := f64((to[0] + to[2] / 2) - (from[0] + from[2] / 2))
	testing.expect(t, ui.drag_to(h, "knob", "there"))
	testing.expect(t, !ui.draggable_dragging(d))
	ui.wait(h, 2000)
	want := math.round(dx / 20) * 20
	testing.expect_value(t, ui.draggable_x(d), want)
	testing.expect_value(t, ui.draggable_y(d), 0)
	testing.expect_value(t, drag_seen.grabbed, 1)
	testing.expect_value(t, drag_seen.released, 1)
	testing.expect_value(t, drag_seen.settled, 1)
	testing.expect_value(t, drag_seen.last, d)
	moved, _ := ui.headless_bounds(h, "knob")
	testing.expect_value(t, f64(moved[0] - from[0]), want)

	// Disabled, a drag moves nothing.
	ui.draggable_disable(d)
	testing.expect(t, !ui.draggable_enabled(d))
	ui.drag_to(h, "knob", "there")
	ui.wait(h, 100)
	testing.expect_value(t, ui.draggable_x(d), want)
	testing.expect_value(t, drag_seen.grabbed, 1)
	ui.draggable_enable(d)
	testing.expect(t, ui.draggable_enabled(d))

	// Moved by the app, then back where it began.
	ui.draggable_set_x(d, 40)
	ui.wait(h, 20)
	testing.expect_value(t, ui.draggable_x(d), 40)
	ui.draggable_reset(d)
	ui.wait(h, 20)
	testing.expect_value(t, ui.draggable_x(d), 0)
	testing.expect_value(t, ui.draggable_velocity(d), 0)
	// Reverted, it drags no more.
	ui.draggable_revert(d)
	ui.drag_to(h, "knob", "there")
	ui.wait(h, 100)
	testing.expect_value(t, ui.draggable_x(d), 0)
	testing.expect_value(t, drag_seen.grabbed, 1)
	ui.release_draggable(d)
}

@(test)
a_draggable_stays_within_its_bounds :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.row({
		ui.column({ui.id("knob"), ui.w(40), ui.h(20), ui.text({"knob"})}),
		ui.column({ui.w(150), ui.h(20)}),
		ui.text({"there"}),
	}))
	// Past its limits it moves less, and lands back within them.
	d := ui.draggable("#knob", {bounds = [4]f64{0, 30, 0, 0}, max_velocity = 1e-9})
	ui.wait(h, 20)
	ui.drag_to(h, "knob", "there")
	ui.wait(h, 2000)
	testing.expect_value(t, ui.draggable_x(d), 30)
	testing.expect_value(t, ui.draggable_y(d), 0)
	ui.release_draggable(d)
}

@(test)
nothing_drags_before_an_interface_shows :: proc(t: ^testing.T) {
	testing.expect(t, ui.draggable("#knob") == nil)
}

Scroll_Seen :: struct {
	entered, left: int,
}
scroll_seen: Scroll_Seen
scroll_entered :: proc(a: ui.Animation) {scroll_seen.entered += 1}
scroll_left :: proc(a: ui.Animation) {scroll_seen.left += 1}

@(test)
an_animation_follows_the_scroll :: proc(t: ^testing.T) {
	scroll_seen = {}
	h := ui.headless(200, 200)
	defer ui.destroy(h)
	offset := ui.scroll(0)
	ui.mount(h, ui.scroll({
		ui.id("list"),
		ui.offset(offset),
		ui.w(200),
		ui.h(100),
		ui.column({
			ui.column({ui.h(300)}),
			ui.column({ui.id("card"), ui.w(40), ui.h(20), ui.text({"card"})}),
			ui.column({ui.h(300)}),
		}),
	}))
	a := ui.animate("#card", {{"width", 200}}, {
		duration = 1000,
		ease = "linear",
		scroll = ui.on_scroll(container = "#list", sync = true, on_enter = scroll_entered, on_leave = scroll_left),
	})
	testing.expect(t, a != nil)
	ui.wait(h, 20)
	r, _ := ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[2], 40)
	// It enters as the list's end meets its start (offset 200) and leaves
	// as the list's start meets its end (320): half way at 260.
	ui.set(offset, 260)
	ui.wait(h, 20)
	r, _ = ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[2], 120)
	testing.expect_value(t, scroll_seen.entered, 1)
	ui.set(offset, 400)
	ui.wait(h, 20)
	r, _ = ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[2], 200)
	testing.expect_value(t, scroll_seen.left, 1)
	ui.set(offset, 0)
	ui.wait(h, 20)
	r, _ = ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[2], 40)
	ui.release_animation(a)
}

@(test)
a_motion_path_moves_along_its_length :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({ui.column({ui.id("dot"), ui.w(10), ui.h(10), ui.text({"dot"})})}))
	path, ok := ui.motion_path("M0 0 H100 V100")
	testing.expect(t, ok)
	testing.expect_value(t, path.length, 200)
	a := ui.animate("#dot", {{"x", path.x}, {"y", path.y}}, {duration = 400, ease = "linear", paused = true})
	// Its handle may go: the animation keeps its own.
	ui.release_motion_path(path)
	ui.animation_seek(a, 100)
	ui.wait(h, 20)
	testing.expect_value(t, ui.utils_get("#dot", "x"), 50)
	testing.expect_value(t, ui.utils_get("#dot", "y"), 0)
	ui.animation_seek(a, 300)
	ui.wait(h, 20)
	testing.expect_value(t, ui.utils_get("#dot", "x"), 100)
	testing.expect_value(t, ui.utils_get("#dot", "y"), 50)
	ui.release_animation(a)
	_, bad := ui.motion_path("M0 0 L")
	testing.expect(t, !bad)
}
