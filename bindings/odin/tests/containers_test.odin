// The containers area: overlay, grid, scroll, split, show, switch_view, each.
package zgx_test

import "core:fmt"
import "core:testing"
import ui "lib:zgx"

@(test)
containers_hold_their_children :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	width := ui.scroll(120)
	ui.mount(h, ui.column({
		ui.overlay({ui.text({"under"}), ui.text({"over"})}),
		ui.grid({ui.style(.Cols, 2), ui.text({"a1"}), ui.text({"a2"})}),
		ui.scroll({ui.h(40), ui.follow(), ui.scrollbar(), ui.text({"scrolled"})}),
		ui.scroll_x({ui.wheel_across(), ui.text({"across"})}),
		ui.split({ui.size(width), ui.split_min(60), ui.text({"left"}), ui.text({"right"})}),
	}))
	for s in ([]string{"under", "over", "a1", "a2", "scrolled", "across", "left", "right"}) {
		testing.expectf(t, ui.has_text(h, s), "%s shows", s)
	}
	// The first pane is `width` wide.
	left, _ := ui.bounds(h, "left")
	right, _ := ui.bounds(h, "right")
	testing.expect(t, right[0] >= left[0] + 120)
}

details :: proc() -> ui.Node {return ui.text({"details"})}
summary :: proc() -> ui.Node {return ui.text({"summary"})}

@(test)
show_makes_the_branch_its_state_picks :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	open := ui.state(false)
	ui.mount(h, ui.column({ui.show(open, details, summary), ui.show(open, details)}))
	testing.expect(t, ui.has_text(h, "summary"))
	testing.expect(t, !ui.has_text(h, "details"))
	ui.set(open, true)
	testing.expect(t, ui.has_text(h, "details"))
	testing.expect(t, !ui.has_text(h, "summary"))
}

tab_view :: proc(tab: int) -> ui.Node {
	switch tab {
	case 0:
		return ui.text({"inbox"})
	case 1:
		return ui.text({"sent"})
	}
	return ui.text({"other"})
}

@(test)
switch_view_makes_what_its_value_chooses :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	tab := ui.state(0)
	ui.mount(h, ui.column({ui.switch_view(tab, tab_view)}))
	testing.expect(t, ui.has_text(h, "inbox"))
	ui.set(tab, 1)
	testing.expect(t, ui.has_text(h, "sent") && !ui.has_text(h, "inbox"))
	ui.set(tab, 7)
	testing.expect(t, ui.has_text(h, "other"))
}

// A switch on a text state (its case given the text) or a boolean state,
// as Luau's `ui.switch` takes any value.
@(test)
switch_view_chooses_by_text_and_by_boolean :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	page, signed_in := ui.state("home"), ui.state(false)
	ui.mount(h, ui.column({
		ui.switch_view(page, proc(page: string) -> ui.Node {
			switch page {
			case "home":
				return ui.text({"Home page"})
			}
			return ui.text({"Page ", page})
		}),
		ui.switch_view(signed_in, proc(on: bool) -> ui.Node {return ui.text({"Signed in" if on else "Signed out"})}),
	}))
	testing.expect(t, ui.has_text(h, "Home page"))
	testing.expect(t, ui.has_text(h, "Signed out"))
	ui.set(page, "settings")
	testing.expect(t, ui.has_text(h, "Page settings") && !ui.has_text(h, "Home page"))
	ui.set(signed_in, true)
	testing.expect(t, ui.has_text(h, "Signed in"))
}

// Tests run on threads of their own: each list's first item is its `data`.
names := [?]string{"ada", "bo", "cy", "di"}
name_of :: proc(r: ui.Row) -> int {return ((cast(^int)r.data)^ + r.index) % len(names)}
name_row :: proc(r: ui.Row) -> ui.Node {return ui.text({names[name_of(r)]})}
name_key :: proc(r: ui.Row) -> u64 {return u64(name_of(r))}
place_row :: proc(r: ui.Row) -> ui.Node {return ui.text({names[name_of(r)], " at ", r.at})}

@(test)
each_makes_a_row_per_item :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	first := 0
	count := ui.state(2)
	ui.mount(h, ui.column({ui.each({count = count, row = name_row, data = &first})}))
	testing.expect(t, ui.has_text(h, "ada") && ui.has_text(h, "bo"))
	testing.expect(t, !ui.has_text(h, "cy"))
	ui.set(count, 3)
	testing.expect(t, ui.has_text(h, "cy"))
	ui.set(count, 1)
	testing.expect(t, !ui.has_text(h, "bo"))
}

@(test)
keyed_each_rows_follow_their_items :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	first := 0
	count := ui.state(3)
	ui.mount(h, ui.column({ui.each({count = count, row = place_row, key = name_key, data = &first})}))
	testing.expect(t, ui.has_text(h, "ada at 0"))
	testing.expect(t, ui.has_text(h, "cy at 2"))
	// The items move up one: each row keeps its elements, its place follows.
	first = 1
	ui.set(count, 2)
	testing.expect(t, ui.has_text(h, "bo at 0"))
	testing.expect(t, ui.has_text(h, "cy at 1"))
	testing.expect(t, !ui.has_text(h, "ada"))
	_ = fmt.tprint
}

@(test)
container_queries_follow_the_containers_size :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	card :: proc(label: string, width: f32) -> ui.Node {
		return ui.div({ui.w(width), ui.container(), ui.text({
			ui.w(50),
			ui.when_container({min_w = 300}, {ui.w(120)}),
			// The last that holds wins.
			ui.when_container({min_w = 500}, {ui.w(160)}),
			ui.when_container({max_w = 100}, {ui.w(20)}),
			label,
		})})
	}
	ui.mount(h, ui.column({card("narrow", 200), card("wide", 400), card("widest", 600), card("tiny", 80)}))
	labels := []string{"narrow", "wide", "widest", "tiny"}
	widths := []f32{50, 120, 160, 20}
	for label, i in labels {
		r, ok := ui.headless_bounds(h, label)
		testing.expectf(t, ok && r[2] == widths[i], "%s is %v wide, not %v", label, widths[i], r[2])
	}
	// Without a container above, no query holds.
	ui.mount(h, ui.div({ui.w(600), ui.text({ui.w(50), ui.when_container({min_w = 300}, {ui.w(120)}), "alone"})}))
	r, _ := ui.headless_bounds(h, "alone")
	testing.expect_value(t, r[2], 50)
}

@(test)
a_scrollbar_style_draws_its_own_rail :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	hinted := ui.state(false)
	track := ui.state(f64(60))
	rail := ui.make_scrollbar_style({
		platform = false,
		thickness = 3,
		strip = 10,
		side = 2,
		ends = 4,
		inset = 0,
		min_thumb = 24,
		fade_ms = 0,
		hint = hinted,
		track = track,
		always_overlay = true,
	})
	ui.mount(h, ui.scroll({ui.w(200), ui.h(100), ui.scrollbar_style(rail), ui.div({ui.h(400), ui.text({"inside"})})}))
	ui.release_scrollbar_style(rail)
	_, thumb, ok := ui.headless_scrollbar(h)
	testing.expect(t, ok, "it has a scrollbar")
	testing.expect_value(t, thumb[3], 0) // hidden until scrolled or hinted
	ui.set(hinted, true)
	ui.wait(h, 300)
	bar, thumb2, _ := ui.headless_scrollbar(h)
	testing.expect_value(t, thumb2[2], 3)
	testing.expect_value(t, thumb2[0] + thumb2[2], 198)
	testing.expect_value(t, bar[3], 60) // its own track
	testing.expect(t, thumb2[3] >= 24 && thumb2[1] + thumb2[3] <= bar[1] + 56.01, "within it, 4 short of its end")
}

@(test)
contents_lays_out_as_its_child_in_its_place :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({
		ui.row({ui.w(300), ui.div({ui.contents(), ui.text({ui.grow(1), "stretched"})})}),
		ui.row({ui.w(300), ui.div({ui.contents(false), ui.text({ui.grow(1), "boxed"})})}),
	}))
	stretched, _ := ui.headless_bounds(h, "stretched")
	boxed, _ := ui.headless_bounds(h, "boxed")
	// The row's child, so it grows to the row's width.
	testing.expect_value(t, stretched[2], 300)
	// In a box of its own sized by its text, it doesn't.
	testing.expect(t, boxed[2] < 300)
}

@(test)
confined_fills_its_parent_and_holds_its_child :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({ui.div({ui.w(240), ui.h(120), ui.confined(ui.text({"preview"}))})}))
	testing.expect(t, ui.has_text(h, "preview"))
	box, _ := ui.headless_bounds(h, "preview", 1)
	testing.expect(t, box[2] == 240 && box[3] == 120, "it fills its parent")
}

portable_builds: int

@(test)
a_portable_moves_between_branches_made_once :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	portable_builds = 0
	wide := ui.state(true)
	panel :: proc() -> ui.Node {
		return ui.portable("panel", ui.component(proc(_: rawptr) -> ui.Node {
			portable_builds += 1
			return ui.text({"panel"})
		}))
	}
	ui.mount(h, ui.show(
		wide,
		proc() -> ui.Node {return ui.row({ui.text({"wide"}), panel()})},
		proc() -> ui.Node {return ui.column({ui.text({"narrow"}), panel()})},
	))
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "wide") && ui.has_text(h, "panel"))
	testing.expect_value(t, portable_builds, 1)
	ui.set(wide, false)
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "narrow") && ui.has_text(h, "panel"))
	testing.expect_value(t, portable_builds, 1)
}

@(test)
a_scrollbar_view_follows_its_scroll_view :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	at := ui.scroll()
	ui.mount(h, ui.overlay({
		ui.w(200),
		ui.h(100),
		ui.scroll({ui.offset(at), ui.div({ui.h(400)})}),
		ui.scrollbar_view(at, 400, {ui.absolute(), ui.right(0), ui.top(0), ui.w(12), ui.h(100)}),
	}))
	bar, _, ok := ui.headless_scrollbar(h)
	testing.expect(t, ok, "it has a scrollbar")
	testing.expect_value(t, bar[3], 100)
}

@(test)
a_virtual_list_can_scroll_with_its_ancestor_and_build_only_what_shows :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.scroll({
		ui.h(100),
		ui.list({count = 100, height = 20, row = proc(r: ui.Row) -> ui.Node {return ui.text({fmt.tprintf("row %d", r.index)})}}, {ui.virtualize_in_ancestor(), ui.list_ahead(0)}),
	}))
	ui.wait(h, 100)
	testing.expect(t, ui.has_text(h, "row 0"))
	testing.expect(t, !ui.has_text(h, "row 60"), "only what shows, nothing ahead")
	// As tall as all its rows, scrolled by the view around it.
	list, _ := ui.headless_bounds(h, "row 0", 2)
	testing.expect_value(t, list[3], 2000)
}

@(test)
a_switch_keeps_focus_on_what_it_builds_again :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	which := ui.state(0)
	presses = 0
	ui.mount(h, ui.column({ui.switch_view(which, proc(v: int) -> ui.Node {
			return ui.button({ui.on_click(proc() {presses += 1}), "Go"})
		}, keep_focus = true)}))
	testing.expect(t, ui.press_key(h, "Tab"))
	ui.set(which, 1)
	ui.wait(h, 0)
	// The new branch's "Go" has the focus the old one had.
	testing.expect(t, ui.press_key(h, "Enter"))
	testing.expect_value(t, presses, 1)
	hold := ui.focus_hold()
	defer ui.free_focus_hold(hold)
	ui.mount(h, ui.column({ui.switch_view(which, proc(v: int) -> ui.Node {
			return ui.button({ui.on_click(proc() {presses += 1}), "Go"})
		}, hold = hold)}))
	testing.expect(t, ui.press_key(h, "Tab"))
	ui.take_focus(hold)
	ui.set(which, 2)
	ui.wait(h, 0)
	testing.expect(t, ui.press_key(h, "Enter"))
	testing.expect_value(t, presses, 2)
}
presses: int
grown_names := [?]string{"ana", "ben", "cy", "di", "ed"}

@(test)
rows_of_a_list_grown_at_its_end_keep_their_places :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	words := ui.items_of(0, 1)
	defer ui.release_items(words)
	ui.mount(h, ui.column({ui.each({items = words, row = proc(r: ui.Row) -> ui.Node {
				return ui.text({grown_names[r.key], " at ", r.at})
			}})}))
	ui.push(words, 2)
	ui.push(words, 3)
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "ana at 0") && ui.has_text(h, "ben at 1"))
	testing.expect(t, ui.has_text(h, "cy at 2") && ui.has_text(h, "di at 3"))
	// Not grown at the end: every place again.
	ui.insert_at(words, 0, 4)
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "ed at 0") && ui.has_text(h, "ana at 1") && ui.has_text(h, "di at 4"))
}

@(test)
a_button_variant_is_its_look_under_its_own_styles :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.row({
		ui.button({ui.button_variant(.Primary), "Save"}),
		ui.button({ui.button_variant(.Ghost), ui.bg(ui.Color_Token.Surface_Raised), "Later"}),
		ui.button({ui.button_variant(.Danger), "Delete"}),
	}))
	for s in ([]string{"Save", "Later", "Delete"}) {
		testing.expectf(t, ui.has_text(h, s), "%s shows", s)
	}
}

@(private = "file")
page_of :: proc(v: int) -> ui.Node {return ui.text({v == 1 ? "page one" : v == 2 ? "page two" : "page three"})}

@(test)
presence_keeps_what_leaves_until_its_exit_ends :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	page := ui.state(1)
	ui.mount(h, ui.column({ui.presence({
			value = page,
			content = page_of,
			enter = {{"opacity", ui.Tween{from = 0, to = 1}}},
			exit = {{"opacity", ui.Tween{from = 1, to = 0}}},
			opts = {duration = 200, ease = "linear"},
		})}))
	testing.expect(t, ui.has_text(h, "page one"))
	// The new enters while the last plays its exit over it.
	ui.set(page, 2)
	ui.wait(h, 50)
	testing.expect(t, ui.has_text(h, "page two"))
	testing.expect(t, ui.has_text(h, "page one"))
	// Its exit ended: gone.
	ui.wait(h, 300)
	testing.expect(t, !ui.has_text(h, "page one"))
	testing.expect(t, ui.has_text(h, "page two"))
}

@(test)
presence_waits_for_what_leaves_before_the_next_enters :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	page := ui.state(1)
	ui.mount(h, ui.column({ui.presence({
			value = page,
			content = page_of,
			exit = {{"opacity", ui.Tween{from = 1, to = 0}}},
			opts = {duration = 200, ease = "linear"},
			wait = true,
		})}))
	ui.set(page, 2)
	ui.wait(h, 50)
	testing.expect(t, ui.has_text(h, "page one"))
	testing.expect(t, !ui.has_text(h, "page two"))
	ui.wait(h, 300)
	testing.expect(t, !ui.has_text(h, "page one"))
	testing.expect(t, ui.has_text(h, "page two"))
	// Changed twice while one leaves: the last value waits, and shows.
	ui.set(page, 3)
	ui.wait(h, 20)
	ui.set(page, 1)
	ui.wait(h, 400)
	testing.expect(t, ui.has_text(h, "page one"))
	testing.expect(t, !ui.has_text(h, "page three"))
}

// The list the test below moves: this test's alone.
@(private = "file")
each_ids: ui.Items

@(test)
each_rows_enter_leave_slide_and_reorder :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	each_ids = ui.items_of(1, 2, 3)
	defer ui.release_items(each_ids)
	ui.mount(h, ui.column({ui.each({
			items = each_ids,
			row = proc(r: ui.Row) -> ui.Node {return ui.text({fmt.tprintf("item %d", r.key)})},
			animate = true,
			enter = {{"opacity", ui.Tween{from = 0, to = 1}}},
			exit = {{"x", ui.Tween{from = 0, to = 100}}},
			opts = {duration = 200, ease = "linear"},
			reorder = proc(from, to: int, _: rawptr) {ui.move_item(each_ids, from, to)},
			item_label = proc(r: ui.Row) -> string {return fmt.tprintf("item %d", r.key)},
		})}))
	testing.expect(t, ui.has_text(h, "item 1") && ui.has_text(h, "item 3"))
	one, _ := ui.headless_bounds(h, "item 1")
	// A row whose item went plays its exit out of the flow, where it
	// stood: the next takes its place at once.
	ui.remove_at(each_ids, 0)
	ui.wait(h, 50)
	testing.expect(t, ui.has_text(h, "item 1"))
	// Its exit plays: a quarter of the way.
	still, _ := ui.headless_bounds(h, "item 1")
	testing.expect_value(t, still[1], one[1])
	testing.expectf(t, still[0] > one[0] + 15 && still[0] < one[0] + 35, "leaving: %v from %v", still, one)
	ui.wait(h, 300)
	testing.expect(t, !ui.has_text(h, "item 1"))
	ui.push(each_ids, 4)
	ui.wait(h, 50)
	testing.expect(t, ui.has_text(h, "item 4"))
	// Alt+Down moves a row, heard as it moves.
	testing.expect(t, ui.click(h, "item 2"))
	testing.expect(t, ui.press_key(h, "ArrowDown", {.Alt}))
	ui.wait(h, 0)
	words := ui.read_items(each_ids, context.temp_allocator)
	testing.expect(t, len(words) == 3 && words[0] == 3 && words[1] == 2 && words[2] == 4)
	testing.expect(t, ui.has_text(h, "Moved item 2 to position 2 of 3"))
	// A drag drops a row over another's top half: before it.
	testing.expect(t, ui.drag_to(h, "item 4", "item 3"))
	ui.wait(h, 0)
	words = ui.read_items(each_ids, context.temp_allocator)
	testing.expect(t, len(words) == 3 && words[0] == 4 && words[1] == 3 && words[2] == 2)
}

// The list the test below empties: this test's alone.
@(private = "file")
named_ids: ui.Items

@(test)
a_named_tree_built_again_for_its_first_animation_keeps_what_it_holds :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	named_ids = ui.items_of(1, 2)
	defer ui.release_items(named_ids)
	page := ui.state(1)
	// Named, built before the thread's first animation: built again once
	// the engine comes, its presence and list keeping their state.
	ui.mount(h, ui.column({
		ui.id("named"),
		ui.presence({value = page, content = page_of, exit = {{"x", ui.Tween{from = 0, to = 100}}}, opts = {duration = 200, ease = "linear"}}),
		ui.each({
			items = named_ids,
			row = proc(r: ui.Row) -> ui.Node {return ui.text({fmt.tprintf("named %d", r.key)})},
			exit = {{"x", ui.Tween{from = 0, to = 100}}},
			opts = {duration = 200, ease = "linear"},
		}),
	}))
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "page one") && ui.has_text(h, "named 2"))
	at, _ := ui.headless_bounds(h, "page one")
	ui.set(page, 2)
	ui.remove_at(named_ids, 1)
	ui.wait(h, 100)
	leaving, _ := ui.headless_bounds(h, "page one")
	testing.expectf(t, leaving[0] > at[0] + 30 && leaving[0] < at[0] + 70, "page one leaving: %v from %v", leaving, at)
	testing.expect(t, ui.has_text(h, "named 2"))
	ui.wait(h, 200)
	testing.expect(t, !ui.has_text(h, "page one") && !ui.has_text(h, "named 2"))
	testing.expect(t, ui.has_text(h, "page two") && ui.has_text(h, "named 1"))
}

// CSS scroll containers, Chrome's numbers: a scroll is as large as what it
// holds where nothing sizes it, shrinks with its siblings by their bases in
// a column too short, and growing takes what is left; a long growing one
// shrinks a fixed sibling unless it holds (`shrink(0)`).
@(test)
an_unsized_scroll_is_as_large_as_what_it_holds :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	fit, head, list, short, held, long, page := ui.ref(), ui.ref(), ui.ref(), ui.ref(), ui.ref(), ui.ref(), ui.ref()
	ui.mount(h, ui.column({
		ui.w(600),
		ui.items(.Start),
		ui.scroll({ui.ref(fit), ui.div({ui.w(120), ui.h(30)})}),
		ui.column({ui.w(200), ui.h(200), ui.div({ui.ref(head), ui.h(40)}), ui.scroll({ui.ref(list), ui.div({ui.h(400)})})}),
		ui.column({
			ui.w(200),
			ui.h(200),
			ui.div({ui.h(40)}),
			ui.scroll({ui.ref(short), ui.grow(1), ui.div({ui.h(20)})}),
			ui.div({ui.h(30)}),
		}),
		ui.column({
			ui.w(200),
			ui.h(200),
			ui.div({ui.ref(held), ui.h(40), ui.shrink(0)}),
			ui.scroll({ui.ref(long), ui.grow(1), ui.div({ui.h(400)})}),
		}),
		ui.row({ui.w(300), ui.h(100), ui.div({ui.w(80)}), ui.scroll({ui.ref(page), ui.grow(1), ui.div({ui.h(300)})})}),
	}))
	near :: proc(a, b: f32) -> bool {return abs(a - b) < 0.01}
	r, _ := ui.bounds(fit)
	testing.expectf(t, r[2] == 120 && r[3] == 30, "fit %v", r)
	a, _ := ui.bounds(head)
	b, _ := ui.bounds(list)
	testing.expectf(t, near(a[3], 18.18) && near(b[3], 181.82), "head %v list %v", a, b)
	r, _ = ui.bounds(short)
	testing.expectf(t, r[3] == 130, "short %v", r)
	a, _ = ui.bounds(held)
	b, _ = ui.bounds(long)
	testing.expectf(t, a[3] == 40 && b[3] == 160, "held %v long %v", a, b)
	r, _ = ui.bounds(page)
	testing.expectf(t, r[2] == 220 && r[3] == 100, "page %v", r)
}

// Focus left where it is (`scroll = false`), and a scroll into view at
// once (`animate = false`) or eased (`true`), as Luau's element methods'
// options say.
@(test)
focus_and_scroll_into_view_take_their_options :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	near, far := ui.ref(), ui.ref()
	defer {ui.release_ref(near); ui.release_ref(far)}
	ui.mount(h, ui.scroll({ui.w(200), ui.h(100), ui.div({ui.h(400)}), ui.input({ui.state(""), ui.ref(near), ui.label("Near")}), ui.div({ui.h(400)}), ui.input({ui.state(""), ui.ref(far), ui.label("Far")}), ui.div({ui.h(400)})}))
	y :: proc(r: ui.Ref) -> f32 {b, _ := ui.bounds(r); return b[1]}
	was := y(near)
	testing.expect(t, ui.focus(near, scroll = false))
	ui.wait(h, 500)
	testing.expect_value(t, y(near), was)
	// At once: there by the next layout.
	testing.expect(t, ui.scroll_into_view(near, animate = false))
	ui.wait(h, 0)
	testing.expect_value(t, y(near), 0)
	// Eased: on its way, then there.
	testing.expect(t, ui.scroll_into_view(far, animate = true))
	ui.wait(h, 0)
	testing.expectf(t, y(far) > 0, "not there at once, got %v", y(far))
	ui.wait(h, 1000)
	testing.expect_value(t, y(far), 0)
}

// A form's error box: how many times its content was made.
Error_Box :: struct {
	made: int,
}
@(private = "file")
error_of :: proc(message: string) -> ui.Node {
	(cast(^Error_Box)context.user_ptr).made += 1
	return ui.text({message})
}

// A text's presence shows nothing for "" (Luau's nil), enters and leaves
// as the text changes, makes its content with its data, and its arguments
// size its box.
@(test)
presence_follows_a_text_showing_nothing_for_empty :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	problem := ui.state("")
	box: Error_Box
	ui.mount(h, ui.column({
		ui.presence({
				value = problem,
				text_content = error_of,
				exit = {{"opacity", ui.Tween{from = 1, to = 0}}},
				opts = {duration = 100, ease = "linear"},
				data = &box,
			}, {ui.w(200), ui.h(30)}),
		ui.text({"form"}),
	}))
	// Its box is as tall as its arguments say, showing nothing or not.
	below, ok := ui.headless_bounds(h, "form")
	testing.expect(t, ok)
	testing.expect_value(t, below[1], 30)
	testing.expect_value(t, box.made, 0)
	ui.set(problem, "Required")
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Required"))
	testing.expect(t, box.made > 0)
	ui.set(problem, "Too short")
	ui.wait(h, 30)
	testing.expect(t, ui.has_text(h, "Required"))
	testing.expect(t, ui.has_text(h, "Too short"))
	ui.wait(h, 300)
	testing.expect(t, !ui.has_text(h, "Required"))
	testing.expect(t, ui.has_text(h, "Too short"))
	// Cleared: what showed leaves, and nothing enters.
	ui.set(problem, "")
	ui.wait(h, 300)
	testing.expect(t, !ui.has_text(h, "Too short"))
	below, _ = ui.headless_bounds(h, "form")
	testing.expect_value(t, below[1], 30)
}
