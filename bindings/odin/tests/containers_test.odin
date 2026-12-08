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
