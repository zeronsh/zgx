// The anim area: styles bound to tweens, springs and loops; spring_to.
package zgx_test

import "core:testing"
import ui "lib:zgx"

@(test)
a_bound_style_follows_its_state :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	open := ui.state(false)
	size := ui.state(1.0)
	ui.mount(h, ui.column({
		ui.column({ui.animated(.W, ui.tween(open, ms = 120, ease = "inOutQuad", from = 40, to = 200)), ui.text({"tweened"})}),
		ui.column({ui.animated(.W, ui.spring(size)), ui.text({"sprung"})}),
		ui.column({
			ui.animated(.Bg, ui.tween(open, from = ui.Color_Token.Surface_Raised, to = ui.rgb(0x5b8def))),
			ui.animated(.Opacity, ui.loop(ms = 800, from = 0.3, to = 1)),
			ui.animated(.X, ui.spring(open, from = 0, to = 24)),
			ui.text({"looped"}),
		}),
	}))
	r, ok := ui.headless_bounds(h, "tweened", 1)
	testing.expect(t, ok)
	testing.expect_value(t, r[2], 40)
	ui.set(open, true)
	ui.set(size, 90)
	// Frame by frame as it waits: half way in, on the way.
	ui.wait(h, 60)
	r, _ = ui.headless_bounds(h, "tweened", 1)
	testing.expectf(t, r[2] > 40 && r[2] < 200, "on the way, got %v", r[2])
	ui.wait(h, 340)
	r, _ = ui.headless_bounds(h, "tweened", 1)
	testing.expect_value(t, r[2], 200)
	ui.wait(h, 2000)
	s, _ := ui.headless_bounds(h, "sprung", 1)
	testing.expect_value(t, s[2], 90)
	testing.expect(t, ui.has_text(h, "looped"))
	// An ease that isn't one binds nothing.
	bad := ui.tween(open, ease = "sideways(3)")
	testing.expect(t, bad.spec == nil)
	// The same parameters, the same curve.
	testing.expect(t, ui.tween(open, ms = 120).spec == ui.tween(size, ms = 120).spec)
}

Landed :: struct {
	n: int,
}
landed_count: Landed
landed :: proc() {landed_count.n += 1}

@(test)
spring_to_runs_a_state_to_its_target :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	page := ui.state(0.0)
	ui.mount(h, ui.column({ui.text({"page ", page})}))
	run := ui.spring_to(page, 3, {response = 300, bounce = 0.1}, landed)
	ui.wait(h, 2000)
	testing.expect_value(t, ui.get(page), 3)
	testing.expect(t, ui.has_text(h, "page 3"))
	testing.expect_value(t, ui.spring_stop(run), 0)
}

tall_part :: proc() -> ui.Node {return ui.div({ui.w(40), ui.h(100), ui.text({"tall part"})})}
short_part :: proc() -> ui.Node {return ui.div({ui.w(40), ui.h(20), ui.text({"short part"})})}
wide_part :: proc() -> ui.Node {return ui.div({ui.w(120), ui.h(20)})}
narrow_part :: proc() -> ui.Node {return ui.div({ui.w(40), ui.h(20)})}

@(test)
layout_changes_ease_their_size_and_moves :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	tall := ui.state(false)
	// Named: the engine made at the first layout element's mount builds
	// this tree again, once.
	ui.mount(h, ui.column({
		ui.id("layout page"),
		ui.column({ui.layout(), ui.layout_duration(200), ui.layout_ease("linear"), ui.layout_clip(), ui.show(tall, tall_part, short_part)}),
		ui.text({"after the box"}),
		ui.row({
			ui.show(tall, wide_part, narrow_part),
			ui.column({ui.layout(.Position), ui.layout_duration(200), ui.layout_ease("linear"), ui.text({"moved"})}),
		}),
	}))
	ui.wait(h, 0)
	before, ok := ui.headless_bounds(h, "after the box")
	testing.expect(t, ok)
	moved_before, _ := ui.headless_bounds(h, "moved", 1)
	ui.set(tall, true)
	// Half way: what follows the box is on its way down, by its margin
	// easing; the moved column eases too, from where it was.
	ui.wait(h, 100)
	half, _ := ui.headless_bounds(h, "after the box")
	testing.expectf(t, half[1] > before[1] + 10 && half[1] < before[1] + 70, "half way: %v from %v", half, before)
	moved_half, _ := ui.headless_bounds(h, "moved", 1)
	ui.wait(h, 300)
	after, _ := ui.headless_bounds(h, "after the box")
	testing.expectf(t, abs(after[1] - (before[1] + 80)) < 0.5, "settled: %v from %v", after, before)
	moved_after, _ := ui.headless_bounds(h, "moved", 1)
	// Layout moved the column 80 points right in its row at once; it
	// showed between on the way.
	testing.expectf(t, abs(moved_after[0] - (moved_before[0] + 80)) < 0.5, "moved: %v from %v", moved_after, moved_before)
	testing.expectf(t, moved_half[0] > moved_before[0] + 10 && moved_half[0] < moved_after[0] - 10, "moving: %v from %v", moved_half, moved_before)
}

shared_a :: proc() -> ui.Node {return ui.div({ui.layout_id("marker"), ui.layout_duration(200), ui.layout_ease("linear"), ui.w(20), ui.h(20), ui.text({"marker"})})}
shared_b :: proc() -> ui.Node {return ui.div({ui.ml(200), ui.layout_id("marker"), ui.layout_duration(200), ui.layout_ease("linear"), ui.w(20), ui.h(20), ui.text({"marker"})})}

@(test)
a_layout_id_moves_from_where_the_last_with_it_showed :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	moved := ui.state(false)
	ui.mount(h, ui.column({ui.show(moved, shared_b, shared_a)}))
	ui.wait(h, 0)
	from, ok := ui.headless_bounds(h, "marker", 1)
	testing.expect(t, ok)
	ui.set(moved, true)
	ui.wait(h, 100)
	half, _ := ui.headless_bounds(h, "marker", 1)
	ui.wait(h, 300)
	to, _ := ui.headless_bounds(h, "marker", 1)
	testing.expectf(t, abs(to[0] - (from[0] + 200)) < 0.5, "landed: %v from %v", to, from)
	testing.expectf(t, half[0] > from[0] + 20 && half[0] < to[0] - 20, "on the way: %v", half)
}

// A number eased after a state, for what takes a Num rather than a style
// (a sound's gain, a 3D object's place): it passes through the values
// between, frame by frame in Rust, and lands.
@(test)
an_eased_number_moves_between_and_lands :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({ui.text({"shown"})}))
	open := ui.state(false)
	n := ui.state(0.0)
	tweened := ui.eased(ui.tween(open, ms = 200, ease = "linear", from = 10, to = 30))
	defer ui.release_eased(tweened)
	sprung := ui.eased(ui.spring(n))
	defer ui.release_eased(sprung)
	looped := ui.eased(ui.loop(ms = 400, ease = "linear", from = 0, to = 4))
	defer ui.release_eased(looped)
	testing.expect(t, tweened.raw != nil && sprung.raw != nil && looped.raw != nil)
	testing.expect_value(t, ui.get(tweened.value), 10)
	testing.expect_value(t, ui.get(sprung.value), 0)

	ui.set(open, true)
	ui.set(n, 5)
	ui.wait(h, 100)
	mid := ui.get(tweened.value)
	testing.expectf(t, mid > 12 && mid < 28, "a tween half way is between, not %v", mid)
	sprung_mid := ui.get(sprung.value)
	testing.expectf(t, sprung_mid > 0.1 && sprung_mid < 4.9, "a spring on its way is between, not %v", sprung_mid)
	round := ui.get(looped.value)
	testing.expectf(t, round > 0 && round < 4, "a loop goes round, not %v", round)
	ui.wait(h, 2000)
	testing.expect_value(t, ui.get(tweened.value), 30)
	testing.expect_value(t, ui.get(sprung.value), 5)

	// Ends that aren't numbers can't make a number.
	bad := ui.eased(ui.tween(open, from = ui.rgb(0x000000), to = ui.rgb(0xffffff)))
	testing.expect(t, bad.raw == nil && bad.value == nil)
}
