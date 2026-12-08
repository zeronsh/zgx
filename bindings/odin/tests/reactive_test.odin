// The reactive area: effects, batches, timers, cleanups and refs.
package zgx_test

import "core:testing"
import ui "lib:zgx"

Effect_Seen :: struct {
	n:    ui.Int,
	runs: int,
	last: int,
}

@(test)
an_effect_runs_again_as_what_it_read_changes_and_a_batch_once :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	seen := Effect_Seen{n = ui.state(1)}
	e := ui.effect(proc(s: ^Effect_Seen) {
			s.runs += 1
			s.last = ui.get(s.n)
		}, &seen)
	ui.mount(h, ui.text({"x"}))
	testing.expect_value(t, seen.runs, 1)
	testing.expect_value(t, seen.last, 1)
	ui.set(seen.n, 2)
	ui.wait(h, 0)
	testing.expect_value(t, seen.runs, 2)
	testing.expect_value(t, seen.last, 2)
	ui.batch(proc(s: ^Effect_Seen) {
			ui.set(s.n, 3)
			ui.set(s.n, 4)
		}, &seen)
	ui.wait(h, 0)
	testing.expect_value(t, seen.runs, 3)
	testing.expect_value(t, seen.last, 4)
	ui.release_effect(e)
	ui.set(seen.n, 5)
	ui.wait(h, 0)
	testing.expect_value(t, seen.runs, 3)
}

Ticks :: struct {
	n: int,
}

@(test)
timers_fire_on_the_interfaces_clock_and_stop :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ticks, once := Ticks{}, Ticks{}
	every := ui.every(100, proc(s: ^Ticks) {s.n += 1}, &ticks)
	after := ui.after(250, proc(s: ^Ticks) {s.n += 1}, &once)
	ui.mount(h, ui.text({"x"}))
	ui.wait(h, 99)
	testing.expect_value(t, ticks.n, 0)
	ui.wait(h, 1)
	testing.expect_value(t, ticks.n, 1)
	ui.wait(h, 200)
	testing.expect_value(t, ticks.n, 3)
	testing.expect_value(t, once.n, 1)
	testing.expect(t, !ui.running(after))
	testing.expect(t, ui.running(every))
	ui.stop(every)
	ui.stop(after)
	ui.wait(h, 500)
	testing.expect_value(t, ticks.n, 3)
	before := ui.now()
	ui.wait(h, 1000)
	testing.expect_value(t, ui.now() - before, 1000)
}

@(test)
an_every_returning_false_stops :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.text({"x"}))
	tick := ui.every(10, proc() -> bool {return false})
	defer ui.stop(tick)
	testing.expect(t, ui.running(tick))
	ui.wait(h, 10)
	testing.expect(t, !ui.running(tick))
}

// The branch below reads them: this test's alone.
cleanup_ref: ui.Ref
cleanups: int

@(test)
a_cleanup_runs_as_its_element_goes_and_a_ref_follows_it :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	shown := ui.state(true)
	cleanup_ref = ui.ref()
	defer ui.release_ref(cleanup_ref)
	ui.mount(h, ui.column({
		ui.show(shown, proc() -> ui.Node {
			return ui.button({ui.ref(cleanup_ref), ui.on_cleanup(proc() {cleanups += 1}), "Target"})
		}),
	}))
	testing.expect(t, ui.has_text(h, "Target"))
	testing.expect_value(t, ui.count(cleanup_ref), 1)
	testing.expect(t, ui.mounted(cleanup_ref))
	at, ok := ui.bounds(cleanup_ref)
	testing.expect(t, ok && at[2] > 0 && at[3] > 0)
	testing.expect(t, ui.focus(cleanup_ref))
	ui.blur(cleanup_ref)
	testing.expect_value(t, cleanups, 0)
	ui.set(shown, false)
	ui.wait(h, 0)
	testing.expect_value(t, cleanups, 1)
	testing.expect(t, !ui.mounted(cleanup_ref))
	_, ok = ui.bounds(cleanup_ref)
	testing.expect(t, !ok)
}
