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
