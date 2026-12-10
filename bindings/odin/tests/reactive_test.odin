// The reactive area: effects, batches, timers, cleanups and refs.
package zgx_test

import "core:fmt"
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

// Rows made by the test below: each row's view is made once per word.
item_rows_made: int

@(test)
items_change_in_place_and_each_keeps_a_rows_view :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ids := ui.items_of(1, 2, 3)
	defer ui.release_items(ids)
	item_rows_made = 0
	names := [?]string{"zero", "one", "two", "three", "four"}
	ui.mount(h, ui.column({ui.each({items = ids, row = proc(r: ui.Row) -> ui.Node {
				item_rows_made += 1
				names := cast(^[5]string)r.data
				return ui.text({names[r.key]})
			}, data = &names})}))
	testing.expect(t, ui.has_text(h, "one") && ui.has_text(h, "three"))
	testing.expect_value(t, item_rows_made, 3)
	ui.push(ids, 4)
	testing.expect(t, ui.has_text(h, "four"))
	testing.expect_value(t, item_rows_made, 4)
	word, ok := ui.remove_at(ids, 0)
	testing.expect(t, ok && word == 1)
	testing.expect(t, !ui.has_text(h, "one"))
	ui.move_item(ids, 2, 0)
	ui.insert_at(ids, 1, 0)
	testing.expect(t, ui.has_text(h, "zero"))
	// Moved and kept: only the new words made rows.
	testing.expect_value(t, item_rows_made, 5)
	got := ui.read_items(ids, context.temp_allocator)
	testing.expect_value(t, len(got), 4)
	testing.expect(t, got[0] == 4 && got[1] == 0 && got[2] == 2 && got[3] == 3)
	testing.expect_value(t, ui.count_items(ids), 4)
	testing.expect_value(t, ui.index_of(ids, 3), 3)
	testing.expect(t, ui.set_key(ids, 1, 1))
	testing.expect(t, ui.has_text(h, "one") && !ui.has_text(h, "zero"))
	_, past := ui.item_at(ids, 9)
	testing.expect(t, !past)
	ui.replace_items(ids, {2})
	testing.expect(t, ui.has_text(h, "two") && !ui.has_text(h, "four"))
}

Peeked :: struct {
	n:    ui.Int,
	runs: int,
}

@(test)
a_peek_reads_without_following_and_text_states_read_in_part :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	seen := Peeked{n = ui.state(1)}
	e := ui.effect(proc(s: ^Peeked) {
			s.runs += 1
			_ = ui.peek(s.n)
		}, &seen)
	defer ui.release_effect(e)
	ui.mount(h, ui.text({"x"}))
	ui.set(seen.n, 2)
	ui.wait(h, 0)
	testing.expect_value(t, seen.runs, 1)
	testing.expect_value(t, ui.peek(seen.n), 2)
	ui.update(seen.n, proc(v: int) -> int {return v * 10})
	testing.expect_value(t, ui.get(seen.n), 20)
	draft := ui.state("Hello hello HELLO")
	ui.update(draft, proc(v: string) -> string {return "Hello hello HELLO!"})
	testing.expect_value(t, ui.peek(draft), "Hello hello HELLO!")
	testing.expect_value(t, ui.sub(draft, 6, 11), "hello")
	testing.expect_value(t, ui.sub(draft, 12, 99), "HELLO!")
	testing.expect_value(t, ui.sub(draft, 50, 99), "")
	found, more := ui.find(draft, "hello")
	testing.expect_value(t, len(found), 1)
	testing.expect(t, len(found) == 1 && found[0] == ui.Match{6, 11})
	testing.expect(t, !more)
	found, more = ui.find(draft, "hello", match_case = false, limit = 2)
	testing.expect_value(t, len(found), 2)
	testing.expect(t, len(found) == 2 && found[0] == ui.Match{0, 5} && found[1] == ui.Match{6, 11})
	testing.expect(t, more)
}

// The input the test below selects in: this test's alone.
editing_ref: ui.Ref

@(test)
a_refs_input_selects_and_replaces_in_characters_or_bytes :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	editing_ref = ui.ref()
	defer ui.release_ref(editing_ref)
	words := ui.state("héllo world")
	rows := ui.ref()
	defer ui.release_ref(rows)
	ui.mount(h, ui.column({
		ui.input({ui.ref(editing_ref), ui.value(words)}),
		ui.scroll({ui.ref(rows), ui.h(50), ui.div({ui.h(500)})}),
		ui.text({ui.ref(rows), "plain"}),
	}))
	// "llo": characters 2 to 5, bytes 3 to 6 (é is two).
	testing.expect(t, ui.set_selection(editing_ref, 2, 5))
	a, f, ok := ui.selection(editing_ref)
	testing.expect(t, ok && a == 2 && f == 5)
	a, f, ok = ui.selection_bytes(editing_ref)
	testing.expect(t, ok && a == 3 && f == 6)
	testing.expect(t, ui.replace_selection(editing_ref, "LP"))
	ui.wait(h, 0)
	testing.expect_value(t, ui.get(words), "héLP world")
	// A caret in bytes, after "hé".
	testing.expect(t, ui.set_selection_bytes(editing_ref, 3))
	a, f, _ = ui.selection(editing_ref)
	testing.expect(t, a == 2 && f == 2)
	m, measured := ui.text_metrics(editing_ref, 400)
	testing.expect(t, measured && m.unwrapped_width > 0 && m.line_height > 0)
	// A scroll view's extent: 500 tall in 50.
	info, scrolls := ui.scroll_info(rows)
	testing.expect(t, scrolls && info.at_start && !info.at_end)
	testing.expect_value(t, info.range, 450)
	// No input, no selection.
	_, _, ok = ui.selection(rows)
	testing.expect(t, !ok)
	// Headless: no host takes pictures.
	testing.expect(t, ui.snapshot(editing_ref) == nil)
}

// What the frame measures told: this test's alone.
measured_frames, measures_told: int
measured_duration: Maybe(f64)

@(test)
a_frame_measure_tells_how_the_frames_came :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.headless_frames(h, 60)
	ui.mount(h, ui.column({ui.text({"frames"})}))
	measured_frames, measures_told, measured_duration = 0, 0, nil
	told :: proc(s: ui.Frame_Sample) {
		measured_frames, measures_told, measured_duration = len(s.times), measures_told + 1, s.duration_ms
	}
	// Over 100 ms at 60 Hz: told once its window is covered, its second
	// frame a refresh after the first.
	ui.measure_frames(proc() {}, told, 100)
	ui.wait(h, 50)
	testing.expect_value(t, measures_told, 0)
	ui.wait(h, 100)
	testing.expect_value(t, measures_told, 1)
	testing.expect(t, measured_frames >= 6 && measured_frames <= 8)
	d, ok := measured_duration.?
	testing.expect(t, ok && d >= 16 && d <= 34)
	// A gesture's: told as it finishes, not before.
	m := ui.begin_frames(told)
	ui.wait(h, 200)
	testing.expect_value(t, measures_told, 1)
	ui.finish_frames(m)
	ui.wait(h, 0)
	testing.expect_value(t, measures_told, 2)
	testing.expect(t, measured_frames >= 11)
}

// What the components read: this test's alone.
Theme_Ctx :: struct {
	name: string,
}

@(test)
a_component_reads_what_the_nearest_node_above_provided :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	outer, inner := Theme_Ctx{"outer"}, Theme_Ctx{"inner"}
	read :: proc(_: rawptr) -> ui.Node {
		v, ok := ui.use_context("theme")
		if !ok {return ui.text({"no theme"})}
		return ui.text({(cast(^Theme_Ctx)v).name})
	}
	ui.mount(h, ui.column({
		ui.provide("theme", &outer),
		ui.component(read),
		ui.column({ui.provide("theme", &inner), ui.component(read)}),
	}))
	testing.expect(t, ui.has_text(h, "outer"))
	testing.expect(t, ui.has_text(h, "inner"))
	// Outside any provider: none.
	other := ui.headless()
	defer ui.destroy(other)
	ui.mount(other, ui.column({ui.component(read)}))
	testing.expect(t, ui.has_text(other, "no theme"))
}

@(test)
a_label_follows_its_state :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	name := ui.state("Play")
	ui.mount(h, ui.column({ui.button({ui.label(name), "▶"})}))
	s, ok := ui.describe(h, "▶", 1)
	testing.expect(t, ok)
	testing.expect_value(t, s.name, "Play")
	ui.set(name, "Pause")
	ui.wait(h, 0)
	s, ok = ui.describe(h, "▶", 1)
	testing.expect_value(t, s.name, "Pause")
}

// A row's text: its builder's name and the theme it was given.
row_theme :: proc(builder: string) -> ui.Node {
	v, ok := ui.use_context("theme")
	if !ok {return ui.text({fmt.tprintf("%s: none", builder)})}
	return ui.text({fmt.tprintf("%s: %s", builder, (cast(^Theme_Ctx)v).name)})
}

@(test)
rows_read_what_the_nodes_above_their_builder_provided :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	theme := Theme_Ctx{"dark"}
	words := ui.items_of(7)
	tab, shown := ui.state(1), ui.state(true)
	ui.mount(h, ui.column({
		ui.provide("theme", &theme),
		ui.each({count = 1, row = proc(r: ui.Row) -> ui.Node {return row_theme("each")}}),
		ui.each({count = 1, key = proc(r: ui.Row) -> u64 {return 9}, row = proc(r: ui.Row) -> ui.Node {return row_theme("each keyed")}}),
		ui.each({items = words, row = proc(r: ui.Row) -> ui.Node {return row_theme("each items")}}),
		ui.list({count = 1, height = 20, row = proc(r: ui.Row) -> ui.Node {return row_theme("list")}}, {ui.h(40)}),
		ui.list({count = 1, height = 20, measured = true, row = proc(r: ui.Row) -> ui.Node {return row_theme("list measured")}}, {ui.h(40)}),
		ui.list({count = 1, height = 20, key = proc(r: ui.Row) -> u64 {return 4}, row = proc(r: ui.Row) -> ui.Node {return row_theme("list keyed")}}, {ui.h(40)}),
		ui.switch_view(tab, proc(v: int) -> ui.Node {return row_theme(fmt.tprintf("switch %d", v))}),
		ui.show(shown, proc() -> ui.Node {return row_theme("show")}, proc() -> ui.Node {return row_theme("hidden")}),
	}))
	ui.wait(h, 50)
	for want in ([]string{"each: dark", "each keyed: dark", "each items: dark", "list: dark", "list measured: dark", "list keyed: dark", "switch 1: dark", "show: dark"}) {
		testing.expectf(t, ui.has_text(h, want), "%q shown", want)
	}
	// Rows made again later are given it too.
	ui.set(tab, 2)
	ui.set(shown, false)
	ui.wait(h, 50)
	testing.expect(t, ui.has_text(h, "switch 2: dark"))
	testing.expect(t, ui.has_text(h, "hidden: dark"))
}

// What the test below reads: this test's alone.
handle_layouts: int
handle_width: ui.Num
handle_seen: ui.Int
handle_followed: int
handle_box: ui.Ref
handle_widths: f32
handle_runs: int

@(test)
a_component_reads_its_node_as_rusts_do :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	outer, field := ui.ref(), ui.ref()
	defer ui.release_ref(outer)
	defer ui.release_ref(field)
	handle_width = ui.state(40.0)
	handle_box = ui.ref()
	defer ui.release_ref(handle_box)
	ui.mount(h, ui.column({ui.ref(outer), ui.column({ui.ref(handle_box), ui.w(handle_width), ui.h(10), ui.text({"box"})}), ui.input({ui.ref(field)})}))
	testing.expect(t, ui.ref_holds(outer, field) && !ui.ref_holds(field, outer))
	testing.expect(t, !ui.editing(outer))
	testing.expect(t, ui.focus_ref(field) && ui.editing(outer))
	_ = ui.assistive_technology(outer)
	ms := ui.refresh_interval(outer)
	testing.expect(t, ms >= 0 && ms < 1000)
	handle_layouts = 0
	testing.expect(t, ui.on_layout(outer, proc() {handle_layouts += 1}))
	@(static) after: int
	after = 0
	testing.expect(t, ui.after_layout(outer, proc() {after += 1}))
	ui.set(handle_width, 80.0)
	ui.wait(h, 50)
	ui.set(handle_width, 120.0)
	ui.wait(h, 50)
	testing.expect_value(t, after, 1)
	testing.expect(t, handle_layouts >= 2)
	r, _ := ui.headless_bounds(h, "box", 1)
	testing.expect_value(t, r[2], 120)
	// Followed bounds: an effect reading them runs again as layout moves.
	handle_widths = 0
	sized := ui.effect(proc() {
		if b, ok := ui.layout_bounds(handle_box); ok {handle_widths = b[2]}
	})
	defer ui.release_effect(sized)
	ui.wait(h, 50)
	testing.expect_value(t, handle_widths, 120)
	ui.set(handle_width, 60.0)
	ui.wait(h, 50)
	testing.expect_value(t, handle_widths, 60)
	_ = ui.text_geometry(handle_box)
	// Untracked reads: setting what they read runs nothing again.
	handle_seen = ui.state(1)
	handle_runs = 0
	e := ui.effect(proc() {
		handle_runs += 1
		ui.untracked(proc() {_ = ui.get(handle_seen)})
	})
	defer ui.release_effect(e)
	ui.set(handle_seen, 2)
	ui.wait(h, 1)
	testing.expect_value(t, handle_runs, 1)
	// flush_sync: inside a batch, what follows a state runs now.
	follows := ui.effect(proc() {handle_followed = 2 * ui.get(handle_seen)})
	defer ui.release_effect(follows)
	@(static) inside: int
	ui.batch(proc() {
		ui.set(handle_seen, 5)
		ui.flush_sync()
		inside = handle_followed
	})
	testing.expect_value(t, inside, 10)
}
