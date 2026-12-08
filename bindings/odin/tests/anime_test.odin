// anime: named elements animated by ui.animate, frame by frame in Rust.
package zgx_test

import "core:testing"
import ui "lib:zgx"

Anime_Seen :: struct {
	completed, began: int,
	last:             ui.Animation,
}
anime_seen: Anime_Seen
anime_completed :: proc(a: ui.Animation) {anime_seen.completed += 1; anime_seen.last = a}
anime_began :: proc(a: ui.Animation) {anime_seen.began += 1}
wider_each :: proc(index, count: int, data: rawptr) -> f64 {return 60 + 20 * f64(index)}

@(test)
an_animation_moves_what_it_names :: proc(t: ^testing.T) {
	anime_seen = {}
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({
		ui.column({ui.id("card"), ui.w(40), ui.h(20), ui.text({"card"})}),
		ui.column({ui.class("dot"), ui.w(10), ui.text({"dot one"})}),
		ui.column({ui.class("dot"), ui.w(10), ui.text({"dot two"})}),
	}))
	a := ui.animate("#card", {{"width", 200}}, {duration = 300, ease = "linear", on_begin = anime_began, on_complete = anime_completed})
	testing.expect(t, a != nil)
	testing.expect_value(t, ui.animation_duration(a), 300)
	ui.wait(h, 150)
	r, ok := ui.headless_bounds(h, "card", 1)
	testing.expect(t, ok)
	testing.expectf(t, r[2] > 80 && r[2] < 160, "half way, got %v", r[2])
	testing.expect(t, !ui.animation_completed(a))
	ui.wait(h, 300)
	r, _ = ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[2], 200)
	testing.expect(t, ui.animation_completed(a))
	testing.expect_value(t, anime_seen.began, 1)
	testing.expect_value(t, anime_seen.completed, 1)
	testing.expect_value(t, anime_seen.last, a)
	// Back again, from where it is.
	ui.animation_reverse(a)
	ui.wait(h, 400)
	r, _ = ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[2], 40)
	ui.release_animation(a)

	// A value per target, and keyframes; paused, then sought.
	b := ui.animate(".dot", {{"width", ui.Per_Target{f = wider_each}}}, {duration = 100, paused = true})
	testing.expect(t, ui.animation_paused(b))
	ui.animation_seek(b, 100)
	ui.wait(h, 20)
	one, _ := ui.headless_bounds(h, "dot one", 1)
	two, _ := ui.headless_bounds(h, "dot two", 1)
	testing.expect_value(t, one[2], 60)
	testing.expect_value(t, two[2], 80)
	ui.release_animation(b)
	c := ui.animate("#card", {{"width", []ui.Anime_Value{100, 300, 120}}}, {duration = 200, ease = "linear"})
	ui.wait(h, 300)
	r, _ = ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[2], 120)
	ui.release_animation(c)

	// Set now, and a target nothing names animates nothing.
	testing.expect(t, ui.set_now("#card", {{"width", 64}}))
	ui.wait(h, 1)
	r, _ = ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[2], 64)
	d := ui.animate("#nothing", {{"width", 10}})
	ui.wait(h, 50)
	testing.expect(t, d != nil)
	ui.release_animation(d)
	// A property that isn't one says why as it builds, and animates nothing.
	e := ui.animate("#card", {{"sideways", 10}}, {duration = 50})
	ui.wait(h, 100)
	r, _ = ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[2], 64)
	ui.release_animation(e)
}

@(test)
nothing_animates_before_an_interface_shows :: proc(t: ^testing.T) {
	testing.expect(t, ui.animate("#card", {{"x", 10}}) == nil)
}
