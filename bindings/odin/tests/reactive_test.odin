// The reactive area: effects, batches, timers, cleanups and refs.
package zgx_test

import "base:runtime"
import "core:fmt"
import "core:slice"
import "core:strings"
import "core:os"
import "core:testing"
import "core:time"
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
	// Counted as found, with no list made.
	n, over := ui.count_matches(draft, "hello")
	testing.expect(t, n == 1 && !over)
	n, over = ui.count_matches(draft, "hello", match_case = false)
	testing.expect(t, n == 3 && !over)
	n, over = ui.count_matches(draft, "hello", match_case = false, limit = 2)
	testing.expect(t, n == 2 && over)
	n, over = ui.count_matches(draft, "")
	testing.expect(t, n == 0 && !over)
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

// What a branch's build owns (`use_*`), and what it saw of `scoped_tick`.
@(thread_local)
scoped_runs: int
@(thread_local)
scoped_tick: ui.Int
Branch_Seen :: struct {
	runs: int,
}
scoped_branch :: proc() -> ui.Node {
	seen := ui.use_new(Branch_Seen)
	ui.use_effect(proc(s: ^Branch_Seen) {
		ui.get(scoped_tick)
		s.runs += 1
		scoped_runs += 1
	}, seen)
	doubled := ui.use_computed(proc() -> int {return 2 * ui.get(scoped_tick)})
	return ui.text({"doubled ", doubled})
}

@(test)
what_a_build_owns_goes_with_what_it_built :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	scoped_runs = 0
	scoped_tick = ui.state(0)
	open := ui.state(true)
	ui.mount(h, ui.column({ui.show(open, scoped_branch)}))
	testing.expect_value(t, scoped_runs, 1)
	ui.set(scoped_tick, 1)
	testing.expect_value(t, scoped_runs, 2)
	testing.expect(t, ui.has_text(h, "doubled 2"))
	// Gone, its effect stops.
	ui.set(open, false)
	testing.expect(t, !ui.has_text(h, "doubled 2"))
	ui.set(scoped_tick, 2)
	testing.expect_value(t, scoped_runs, 2)
	// Shown again: a build of its own, made anew.
	ui.set(open, true)
	testing.expect_value(t, scoped_runs, 3)
	testing.expect(t, ui.has_text(h, "doubled 4"))
	ui.set(scoped_tick, 3)
	testing.expect_value(t, scoped_runs, 4)
	// Made outside a build, the app's: it runs on.
	outside := ui.use_effect(proc() {
		ui.get(scoped_tick)
		scoped_runs += 10
	})
	defer ui.release_effect(outside)
	ui.set(open, false)
	ui.set(scoped_tick, 4)
	testing.expect_value(t, scoped_runs, 24)
}

bump :: proc(n: ui.Int) {ui.add(n, 1)}
counted_row :: proc(r: ui.Row) -> ui.Node {
	n := ui.use_state(0)
	return ui.row({
		ui.button({ui.on_click(bump, n), fmt.tprintf("row %d", r.index)}),
		ui.text({fmt.tprintf("count %d: ", r.index), n}),
	})
}

@(test)
each_row_keeps_a_state_of_its_own :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	shown := ui.state(true)
	ui.mount(h, ui.column({ui.show(shown, proc() -> ui.Node {return ui.each({count = 2, row = counted_row})})}))
	testing.expect(t, ui.click(h, "row 1"))
	testing.expect(t, ui.click(h, "row 1"))
	testing.expect(t, ui.has_text(h, "count 0: 0"))
	testing.expect(t, ui.has_text(h, "count 1: 2"))
	// Made again, its rows are new.
	ui.set(shown, false)
	ui.set(shown, true)
	testing.expect(t, ui.has_text(h, "count 1: 0"))
}

@(test)
a_debounced_state_follows_once_its_source_rests :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	query := ui.state("a")
	settled := ui.debounced(query, 100)
	defer ui.release_computed(settled)
	ui.mount(h, ui.column({ui.text({settled})}))
	ui.set(query, "ab")
	ui.wait(h, 60)
	ui.set(query, "abc")
	ui.wait(h, 60)
	// Typing again began the wait again.
	testing.expect_value(t, ui.peek(settled), "a")
	ui.wait(h, 80)
	testing.expect_value(t, ui.peek(settled), "abc")
	testing.expect(t, ui.has_text(h, "abc"))
	// `every`: told at a rest at the value it held.
	offset := ui.state(10)
	rested := ui.debounced(offset, 50, every = true)
	defer ui.release_computed(rested)
	debounced_rested = rested
	told := ui.effect(proc() {_ = ui.get(debounced_rested); debounced_rests += 1})
	defer ui.release_effect(told)
	debounced_rests = 0
	ui.set(offset, 20)
	ui.set(offset, 10)
	ui.wait(h, 100)
	testing.expect_value(t, debounced_rests, 1)
	testing.expect_value(t, ui.peek(rested), 10)
}
debounced_rested: ui.Int
debounced_rests: int

sorted_prices := [?]f64{30, 10, 20, 10, 40}
sorted_cheap_only: ui.Bool

@(test)
a_sorted_list_keeps_its_order_as_its_source_changes :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	rows := ui.items_of(0, 1, 2, 3)
	defer ui.release_items(rows)
	sorted_cheap_only = ui.state(false)
	by_price := ui.sorted_items(rows, proc(a, b: u64) -> bool {return sorted_prices[a] < sorted_prices[b]}, proc(w: u64) -> bool {
		return !ui.get(sorted_cheap_only) || sorted_prices[w] < 25
	})
	defer ui.release_sorted(by_price)
	// Equal prices (1 and 3) keep the source's order.
	testing.expect(t, slice.equal(ui.read_items(by_price.items, context.temp_allocator), []u64{1, 3, 2, 0}))
	ui.push(rows, 4)
	ui.remove_at(rows, 1)
	ui.wait(h, 1)
	testing.expect(t, slice.equal(ui.read_items(by_price.items, context.temp_allocator), []u64{3, 2, 0, 4}))
	// A state `keep` reads filters it again.
	ui.set(sorted_cheap_only, true)
	ui.wait(h, 1)
	testing.expect(t, slice.equal(ui.read_items(by_price.items, context.temp_allocator), []u64{3, 2}))
	ui.set(sorted_cheap_only, false)
	descending := ui.sorted_items(rows, proc(a, b: u64) -> bool {return sorted_prices[a] < sorted_prices[b]}, descending = true)
	defer ui.release_sorted(descending)
	ui.push(rows, 1)
	ui.wait(h, 1)
	// Last first, equal prices (3, then 1) still in the source's order.
	testing.expect(t, slice.equal(ui.read_items(descending.items, context.temp_allocator), []u64{4, 0, 2, 3, 1}))
}

loads_asked: [dynamic]ui.Load
load_key: ui.Int

@(test)
a_resource_follows_its_loads_and_drops_stale_answers :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	clear(&loads_asked)
	load_key = ui.state(1)
	r := ui.resource(proc(l: ui.Load) {
		_ = ui.get(load_key)
		append(&loads_asked, l)
	})
	status :: proc(r: ^ui.Resource) -> ui.Load_Status {return ui.Load_Status(ui.peek(r.status))}
	testing.expect(t, len(loads_asked) == 1 && ui.peek(r.loading) && status(r) == .Loading)
	// What it read changed: it loads again, and the first answer, late, is dropped.
	ui.set(load_key, 2)
	ui.wait(h, 1)
	testing.expect_value(t, len(loads_asked), 2)
	testing.expect(t, !ui.answer(loads_asked[0]) && ui.peek(r.loading))
	testing.expect(t, ui.fail(loads_asked[1], "offline"))
	testing.expect(t, !ui.peek(r.loading) && status(r) == .Failed && ui.peek(r.error) == "offline")
	// Tried again: loading again, then ready.
	ui.reload(r)
	ui.wait(h, 1)
	testing.expect(t, len(loads_asked) == 3 && status(r) == .Loading)
	testing.expect(t, ui.answer(loads_asked[2]))
	testing.expect(t, status(r) == .Ready && ui.peek(r.error) == "" && !ui.peek(r.loading))
	// Loading again once ready stays ready, what it showed kept meanwhile.
	ui.reload(r)
	ui.wait(h, 1)
	testing.expect(t, ui.peek(r.loading) && status(r) == .Ready)
	// Released, an answer still out is dropped.
	last := loads_asked[3]
	ui.release_resource(r)
	testing.expect(t, !ui.answer(last))
	delete(loads_asked)
	loads_asked = nil
}

Page_Asked :: struct {
	l:      ui.Page_Load,
	cursor: string,
}
pages_asked: [dynamic]Page_Asked
page_query: ui.Str

@(test)
pages_load_one_at_a_time_and_again_from_the_start :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	clear(&pages_asked)
	page_query = ui.state("")
	p := ui.paged(proc(l: ui.Page_Load, cursor: string) {
		if l.first {_ = ui.get(page_query)}
		append(&pages_asked, Page_Asked{l, strings.clone(cursor, context.temp_allocator)})
	})
	defer ui.release_paged(p)
	words :: proc(p: ^ui.Paged) -> []u64 {return ui.read_items(p.items, context.temp_allocator)}
	testing.expect(t, len(pages_asked) == 1 && pages_asked[0].cursor == "")
	testing.expect(t, ui.answer(pages_asked[0].l, {1, 2}, "c2"))
	testing.expect(t, slice.equal(words(p), []u64{1, 2}) && !ui.peek(p.done) && ui.Load_Status(ui.peek(p.status)) == .Ready)
	ui.more(p)
	ui.more(p) // one is out: nothing
	testing.expect(t, len(pages_asked) == 2 && pages_asked[1].cursor == "c2")
	testing.expect(t, ui.fail(pages_asked[1].l, "timeout"))
	// A later page failing keeps what loaded.
	testing.expect(t, ui.Load_Status(ui.peek(p.status)) == .Ready && ui.peek(p.error) == "timeout")
	ui.more(p)
	testing.expect(t, ui.answer(pages_asked[2].l, {3}, ""))
	testing.expect(t, slice.equal(words(p), []u64{1, 2, 3}) && ui.peek(p.done) && ui.peek(p.error) == "")
	ui.more(p) // done: nothing
	testing.expect_value(t, len(pages_asked), 3)
	// A new query loads from the start; a page asked before it is dropped.
	ui.set(page_query, "x")
	ui.wait(h, 1)
	testing.expect(t, len(pages_asked) == 4 && pages_asked[3].cursor == "" && ui.Load_Status(ui.peek(p.status)) == .Loading)
	testing.expect(t, !ui.answer(pages_asked[2].l, {7}, ""))
	testing.expect(t, ui.answer(pages_asked[3].l, {9}, "c9"))
	testing.expect(t, slice.equal(words(p), []u64{9}) && !ui.peek(p.done))
	delete(pages_asked)
	pages_asked = nil
}

@(test)
optimistic_writes_settle_as_their_saves_answer :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	liked := ui.state(false)
	ui.settle(ui.optimistic(liked, true), false)
	testing.expect_value(t, ui.peek(liked), false)
	count := ui.state(0)
	// Overlapping: an older failing leaves the newer showing, which then
	// goes back past both.
	a := ui.optimistic(count, 1)
	b := ui.optimistic(count, 2)
	ui.settle(a, false)
	testing.expect_value(t, ui.peek(count), 2)
	ui.settle(b, false)
	testing.expect_value(t, ui.peek(count), 0)
	// A newer kept settles the older: its failure puts nothing back.
	c := ui.optimistic(count, 5)
	d := ui.optimistic(count, 6)
	ui.settle(d, true)
	ui.settle(c, false)
	testing.expect_value(t, ui.peek(count), 6)
	name := ui.state("draft")
	e := ui.optimistic(name, "saved")
	testing.expect_value(t, ui.peek(name), "saved")
	ui.settle(e, false)
	testing.expect_value(t, ui.peek(name), "draft")
}

@(test)
persisted_states_are_saved_across_interfaces :: proc(t: ^testing.T) {
	temp, _ := os.temp_directory(context.temp_allocator)
	dir := fmt.tprintf("%s/zgx-odin-persist-%d", temp, os.get_pid())
	defer os.remove_all(dir)
	testing.expect(t, ui.persist_storage(dir = dir))
	testing.expect(t, !ui.persist_storage(app_id = "../elsewhere"))
	{
		h := ui.headless()
		ui.mount(h, ui.column({ui.text({"settings"})}))
		count := ui.persist("count", 1)
		name := ui.persist("name", "café")
		testing.expect_value(t, ui.peek(count), 1)
		// The same key is the same state; another type's is none.
		testing.expect(t, ui.persist("count", 7) == count && ui.persist("count", "seven") == nil)
		ui.set(count, 5)
		ui.wait(h, 300)
		// Saved within 250 ms of the change, the interface still up (by
		// the writer's thread: looked for until it has written).
		saved: []u8
		for _ in 0 ..< 200 {
			saved, _ = os.read_entire_file_from_path(fmt.tprintf("%s/count.json", dir), context.temp_allocator)
			if string(saved) == "5" {break}
			time.sleep(5 * time.Millisecond)
		}
		testing.expect_value(t, string(saved), "5")
		ui.set(name, "naïve \"quoted\"")
		// The rest as the interface ends.
		ui.destroy(h)
	}
	{
		h := ui.headless()
		defer ui.destroy(h)
		testing.expect_value(t, ui.peek(ui.persist("count", 1)), 5)
		testing.expect_value(t, ui.peek(ui.persist("name", "")), "naïve \"quoted\"")
		// A file that isn't the type: its initial value.
		_ = os.write_entire_file(fmt.tprintf("%s/flag.json", dir), transmute([]u8)string(`"yes"`))
		testing.expect_value(t, ui.peek(ui.persist("flag", true)), true)
		on := ui.persist("ratio", 0.5)
		ui.set(on, 0.25)
		ui.save_persisted()
		saved, _ := os.read_entire_file_from_path(fmt.tprintf("%s/ratio.json", dir), context.temp_allocator)
		testing.expect_value(t, string(saved), "0.25")
	}
	ui.persist_storage()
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

// What the texts from procs below read and count.
Mail_Row :: struct {
	subject: string,
	asked:   int,
}
@(private = "file")
derived_suffix: ui.Str
@(private = "file")
derived_rows: [40]Mail_Row
@(private = "file")
derived_open: ui.Bool

@(private = "file")
derived_subject :: proc(m: ^Mail_Row) -> string {
	m.asked += 1
	return fmt.tprintf("%s%s", m.subject, ui.get(derived_suffix))
}
@(private = "file")
derived_row :: proc(r: ui.Row) -> ui.Node {
	return ui.text({ui.reactive_text(derived_subject, &derived_rows[r.index])})
}
@(private = "file")
derived_list :: proc() -> ui.Node {
	return ui.list({count = len(derived_rows), row = derived_row, height = 20}, {ui.h(200)})
}
@(private = "file")
asked_in_all :: proc() -> (n: int) {
	for m in derived_rows {n += m.asked}
	return
}

@(test)
a_text_from_a_proc_follows_what_it_reads_and_goes_with_its_row :: proc(t: ^testing.T) {
	h := ui.headless(400, 400)
	defer ui.destroy(h)
	derived_suffix = ui.state("")
	derived_open = ui.state(true)
	for &m, i in derived_rows {m = {subject = fmt.aprintf("Mail %d", i)}}
	defer for m in derived_rows {delete(m.subject)}
	ui.mount(h, ui.column({ui.show(derived_open, derived_list)}))
	testing.expect(t, ui.has_text(h, "Mail 0"))
	testing.expect(t, ui.has_text(h, "Mail 9"))
	testing.expect(t, !ui.has_text(h, "Mail 39"))
	// Only the rows made ask: the 200-point list's ten and those made past
	// its end, never all forty.
	shown := asked_in_all()
	testing.expect(t, shown >= 10 && shown < len(derived_rows))
	ui.set(derived_suffix, " (read)")
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Mail 0 (read)"))
	testing.expect_value(t, asked_in_all(), 2 * shown)
	// The rows gone, their texts are: nothing asks them again.
	ui.set(derived_open, false)
	ui.wait(h, 0)
	testing.expect(t, !ui.has_text(h, "Mail 0 (read)"))
	ui.set(derived_suffix, " (old)")
	ui.wait(h, 0)
	testing.expect_value(t, asked_in_all(), 2 * shown)
}

@(private = "file")
joined_count: ui.Int
@(private = "file")
joined :: proc() -> string {return fmt.tprintf("%d left of %d", ui.get(joined_count), 10)}

@(test)
a_text_proc_lets_go_of_its_temporary_text_as_it_returns :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	joined_count = ui.state(3)
	ui.mount(h, ui.column({ui.text({"Now: ", ui.reactive_text(joined)}), ui.rich({ui.span({ui.reactive_text(joined)})})}))
	testing.expect(t, ui.has_text(h, "Now: 3 left of 10"))
	testing.expect(t, ui.has_text(h, "3 left of 10"))
	ui.set(joined_count, 4)
	ui.wait(h, 0)
	// The thread's temporary arena, which the procs write their texts to:
	// as full after a thousand changes as before them.
	arena := &runtime.global_default_temp_allocator_data.arena
	testing.expect(t, context.temp_allocator.data == &runtime.global_default_temp_allocator_data)
	used := arena.total_used
	for i in 0 ..< 1000 {
		ui.set(joined_count, i)
		ui.wait(h, 0)
	}
	testing.expect(t, ui.has_text(h, "Now: 999 left of 10"))
	testing.expect(t, ui.has_text(h, "999 left of 10"))
	testing.expect_value(t, arena.total_used, used)
}

Shown_Text :: struct {
	text: ui.Str,
	runs: int,
}
@(private = "file")
greeting_name: ui.Str
@(private = "file")
greeting_loud: ui.Bool

@(test)
a_computed_text_follows_and_tells_only_of_a_change :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	greeting_name = ui.state("Ada")
	greeting_loud = ui.state(false)
	greeting := ui.computed(proc() -> string {
		name := ui.get(greeting_name)
		return ui.get(greeting_loud) ? strings.to_upper(name, context.temp_allocator) : name
	})
	defer ui.release_computed(greeting)
	seen := Shown_Text{text = greeting}
	e := ui.effect(proc(s: ^Shown_Text) {_ = ui.get(s.text); s.runs += 1}, &seen)
	defer ui.release_effect(e)
	ui.mount(h, ui.text({"Hello, ", greeting}))
	testing.expect(t, ui.has_text(h, "Hello, Ada"))
	testing.expect_value(t, seen.runs, 1)
	ui.set(greeting_loud, true)
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Hello, ADA"))
	testing.expect_value(t, ui.get(greeting), "ADA")
	testing.expect_value(t, seen.runs, 2)
	// Read again, the same text: nothing told.
	ui.set(greeting_name, "ada")
	ui.wait(h, 0)
	testing.expect_value(t, seen.runs, 2)
}

// The test below's: the element measured, the width it is given, and the
// layout a computed makes of the width measured.
@(private = "file")
sized_ref: ui.Ref
@(private = "file")
given_width: ui.Num

@(test)
a_computed_follows_a_refs_size_as_a_container_query_does :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	sized_ref = ui.ref()
	defer ui.release_ref(sized_ref)
	given_width = ui.state(f64(800))
	wide := ui.computed(proc() -> bool {
		width, _, ok := ui.ref_size(sized_ref)
		return ok && width >= 600
	})
	// Nothing measured before it mounts.
	_, _, ok := ui.ref_size(sized_ref)
	testing.expect(t, !ok)
	ui.mount(h, ui.column({ui.div({ui.ref(sized_ref), ui.w(given_width), ui.h(40)})}))
	ui.wait(h, 16)
	width, height, measured := ui.ref_size(sized_ref)
	testing.expect(t, measured)
	testing.expect_value(t, width, 800)
	testing.expect_value(t, height, 40)
	testing.expect(t, ui.get(wide))
	// Narrower: laid out, and what reads its width asked again.
	ui.set(given_width, 400)
	ui.wait(h, 16)
	width, _, _ = ui.ref_size(sized_ref)
	testing.expect_value(t, width, 400)
	testing.expect(t, !ui.get(wide))
}

// The test below's: how often the effect reading a scroll state ran.
@(private = "file")
peeked_runs: int
@(private = "file")
peeked_scroll: ui.Scroll

@(test)
a_scroll_state_is_peeked_without_being_followed :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	peeked_scroll = ui.scroll()
	peeked_runs = 0
	ui.set(peeked_scroll, 120)
	testing.expect_value(t, ui.peek(peeked_scroll), 120)
	ui.effect(proc() {
		_ = ui.peek(peeked_scroll)
		peeked_runs += 1
	})
	ui.set(peeked_scroll, 240)
	ui.wait(h, 0)
	testing.expect_value(t, ui.peek(peeked_scroll), 240)
	testing.expect_value(t, peeked_runs, 1)
}
