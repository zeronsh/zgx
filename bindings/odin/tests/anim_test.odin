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
