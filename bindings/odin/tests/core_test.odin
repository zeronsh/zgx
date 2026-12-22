// Core's elements as Luau's are: a list takes a scroll view's options, an
// element is disabled now or as a state says, and text is never a template.
package zgx_test

import "core:fmt"
import "core:slice"
import "core:testing"
import "core:time"
import ui "lib:zgx"

@(private = "file")
lettered :: proc(r: ui.Row) -> ui.Node {return ui.text({fmt.tprintf("line %d", r.index)})}

// A list of 20 rows of 20 in 100 points, over 300 more of a page: a wheel
// over it scrolls it to its end, and what is left goes on to the page
// unless the list keeps it (`overscroll_contain`).
@(private = "file")
page :: proc(page, list: ui.Scroll, contain: bool) -> ui.Node {
	options := [?]ui.Arg{ui.h(100), ui.overscroll_contain(contain)}
	return ui.scroll({
		ui.h(100),
		ui.offset(page),
		ui.list({count = 20, height = 20, offset = list, row = lettered}, options[:]),
		ui.div({ui.h(300)}),
	})
}

@(test)
a_list_keeps_a_wheel_past_its_end_from_the_page_when_contained :: proc(t: ^testing.T) {
	for contain in ([?]bool{false, true}) {
		h := ui.headless(300, 100)
		defer ui.destroy(h)
		outer, inner := ui.scroll(), ui.scroll()
		ui.mount(h, page(outer, inner, contain))
		// To its end, then past it in a gesture of its own: one latches to
		// the view it starts on for 300 ms of real time, as macOS's do.
		for gesture in 0 ..< 2 {
			if gesture > 0 {time.sleep(350 * time.Millisecond)}
			testing.expect(t, ui.wheel_over(h, "line 1" if ui.get(inner) == 0 else "line 19", 0, 1000))
			ui.wait(h, 100)
		}
		testing.expect_value(t, ui.get(inner), 300)
		if contain {
			testing.expect_value(t, ui.get(outer), 0)
		} else {
			testing.expect(t, ui.get(outer) > 0, "past its end, the page scrolls")
		}
	}
}

@(test)
a_list_takes_a_scrollbar :: proc(t: ^testing.T) {
	h := ui.headless(300, 100)
	defer ui.destroy(h)
	ui.mount(h, ui.list({count = 50, height = 20, row = lettered}, {ui.h(100)}))
	_, _, shown := ui.headless_scrollbar(h)
	testing.expect(t, !shown, "none unless asked for")
	ui.mount(h, ui.list({count = 50, height = 20, row = lettered}, {ui.h(100), ui.scrollbar()}))
	_, _, shown = ui.headless_scrollbar(h)
	testing.expect(t, shown)
}

// Tab moves focus down its rows of 20 in 100 points: with 40 kept clear at
// its edges, the fourth row (60 to 80) scrolls into what is left (to 60).
@(test)
a_list_keeps_its_scroll_padding_clear_as_focus_moves :: proc(t: ^testing.T) {
	for padding in ([?]f32{0, 40}) {
		h := ui.headless(300, 100)
		defer ui.destroy(h)
		offset := ui.scroll()
		options := [?]ui.Arg{ui.h(100), ui.scroll_padding(padding)}
		button_row :: proc(r: ui.Row) -> ui.Node {return ui.button({ui.h(20), fmt.tprintf("line %d", r.index)})}
		ui.mount(h, ui.list({count = 50, height = 20, offset = offset, row = button_row}, options[:]))
		testing.expect(t, ui.click(h, "line 0"))
		for _ in 0 ..< 3 {testing.expect(t, ui.press_key(h, "Tab"))}
		ui.wait(h, 100)
		testing.expect_value(t, ui.get(offset), 0 if padding == 0 else 20)
	}
}

// As above, by side: only the bottom's 40 moves the fourth row, and a
// proc's sides follow the state it reads. A scroll view's as a list's.
@(test)
a_scroll_padding_is_kept_by_side_and_followed :: proc(t: ^testing.T) {
	@(thread_local)
	bottom: ui.Num
	sides_of :: proc(_: rawptr) -> ui.Prop {return ui.scroll_padding_sides(top = 10, bottom = f32(ui.get(bottom)))}
	for padding, i in ([?]ui.Prop{ui.scroll_padding_sides(top = 40), ui.scroll_padding_sides(bottom = 40), ui.scroll_padding(sides_of)}) {
		for in_list in ([?]bool{true, false}) {
			h := ui.headless(300, 100)
			defer ui.destroy(h)
			bottom = ui.state(f64(0))
			defer ui.release_state(bottom)
			offset := ui.scroll()
			button_row :: proc(r: ui.Row) -> ui.Node {return ui.button({ui.h(20), fmt.tprintf("line %d", r.index)})}
			if in_list {
				options := [?]ui.Arg{ui.h(100), padding}
				ui.mount(h, ui.list({count = 50, height = 20, offset = offset, row = button_row}, options[:]))
			} else {
				rows := make([dynamic]ui.Arg, context.temp_allocator)
				append(&rows, ui.h(100), ui.offset(offset), padding)
				for r in 0 ..< 50 {append(&rows, button_row({index = r}))}
				ui.mount(h, ui.scroll(rows[:]))
			}
			ui.set(bottom, 40)
			testing.expect(t, ui.click(h, "line 0"))
			for _ in 0 ..< 3 {testing.expect(t, ui.press_key(h, "Tab"))}
			ui.wait(h, 100)
			testing.expect_value(t, ui.get(offset), 0 if i == 0 else 20)
		}
	}
}

// Its own: tests run on threads at once, and containers_test's switch
// test counts `presses`.
@(thread_local)
disabled_presses: int

@(test)
an_element_is_disabled_now_or_as_a_state_says :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	disabled_presses = 0
	press :: proc() {disabled_presses += 1}
	ui.mount(h, ui.column({ui.button({ui.disabled(true), ui.on_click(press), "Off"}), ui.button({ui.on_click(press), "On"})}))
	testing.expect(t, ui.click(h, "Off"))
	testing.expect(t, ui.click(h, "On"))
	testing.expect_value(t, disabled_presses, 1)
	busy := ui.state(true)
	ui.mount(h, ui.button({ui.disabled(busy), ui.disabled({ui.opacity(0.5)}), ui.on_click(press), "Save"}))
	testing.expect(t, ui.click(h, "Save"))
	testing.expect_value(t, disabled_presses, 1)
	ui.set(busy, false)
	ui.wait(h, 0)
	testing.expect(t, ui.click(h, "Save"))
	testing.expect_value(t, disabled_presses, 2)
}

// Luau's `literal`: Odin's text never was a template.
@(test)
text_shows_braces_as_they_are :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.text({"Hello {name}"}))
	testing.expect(t, ui.has_text(h, "Hello {name}"))
}

@(private = "file")
wider_theme: ui.Theme
@(private = "file")
themed_wider: ui.Bool

// A token's value as a width: its theme's, under a subtree's own.
@(test)
a_subtree_takes_a_theme_of_its_own :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	side := ui.token("core_test.side")
	testing.expect(t, ui.declare(side, "40"))
	wider_theme = ui.make_theme(tokens = {{side, "90"}})
	defer ui.release_theme(wider_theme)
	testing.expect(t, wider_theme != nil)
	testing.expect(t, ui.make_theme(tokens = {{ui.token("accent"), "not a colour"}}) == nil, "no value of it")
	box :: proc(label: string, side: ui.Token) -> ui.Node {return ui.div({ui.w(side), ui.h(10), ui.text({label})})}
	ui.mount(h, ui.column({box("outside", side), ui.column({ui.theme(wider_theme), box("inside", side)})}))
	outside, _ := ui.headless_bounds(h, "outside", 1)
	inside, _ := ui.headless_bounds(h, "inside", 1)
	testing.expect_value(t, outside[2], 40)
	testing.expect_value(t, inside[2], 90)
	// Picked as a state says.
	themed_wider = ui.state(false)
	pick :: proc() -> ui.Theme {return wider_theme if ui.get(themed_wider) else nil}
	ui.mount(h, ui.column({ui.theme(pick), box("picked", side)}))
	picked, _ := ui.headless_bounds(h, "picked", 1)
	testing.expect_value(t, picked[2], 40)
	ui.set(themed_wider, true)
	ui.wait(h, 0)
	picked, _ = ui.headless_bounds(h, "picked", 1)
	testing.expect_value(t, picked[2], 90)
}

// Themes as Luau's `ui.theme` has them: one registered from its JSON, named
// among the rest, a default a choice of the app's keeps, its tokens read, and
// a pair followed as the system's appearance is (dark until a host says).
@(test)
themes_register_read_and_follow_the_system :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	name, ok := ui.register_theme(`{"name": "core-test-paper", "type": "light", "tokens": {"accent": "#ff0000"}}`)
	defer delete(name)
	testing.expectf(t, ok && name == "core-test-paper", "registered: %s", name)
	why, bad := ui.register_theme(`{"type": "light"}`, context.temp_allocator)
	testing.expectf(t, !bad && why != "", "no name: %s", why)
	testing.expect(t, slice.contains(ui.theme_names(context.temp_allocator), "core-test-paper"))
	testing.expect(t, ui.default_theme("core-test-paper"))
	now, kind := ui.current_theme()
	testing.expect_value(t, now, "core-test-paper")
	testing.expect_value(t, kind, ui.Theme_Kind.Light)
	accent, is_color := ui.token_value(ui.token("accent")).(ui.Rgba)
	testing.expect(t, is_color && accent == ui.Rgba{0xff0000ff})
	gap := ui.token("core_test.gap")
	testing.expect(t, ui.declare(gap, "12"))
	spacing, is_number := ui.token_value(gap).(f64)
	testing.expect(t, is_number && spacing == 12)
	testing.expect(t, ui.token_value(ui.token("core_test.unset")) == nil)
	// The app's choice stands over a default.
	testing.expect(t, ui.set_theme("zgx-dark"))
	ui.default_theme("core-test-paper")
	now, kind = ui.current_theme()
	testing.expect_value(t, now, "zgx-dark")
	testing.expect_value(t, kind, ui.Theme_Kind.Dark)
	// The system's appearance followed: dark here, so the first.
	ui.follow_system_theme([2]string{"core-test-paper", "zgx-light"})
	now, _ = ui.current_theme()
	testing.expect_value(t, now, "core-test-paper")
	ui.follow_system_theme(nil)
}

// Rows 40 tall, a header each ten (10 tall): given by place.
@(private = "file")
sectioned :: proc(r: ui.Row) -> f32 {return 10 if r.index % 10 == 0 else 40}
@(private = "file")
header :: proc(r: ui.Row) -> bool {return r.index % 10 == 0}

@(test)
a_list_gives_its_rows_heights :: proc(t: ^testing.T) {
	h := ui.headless(300, 100)
	defer ui.destroy(h)
	ui.mount(h, ui.list({count = 40, row = lettered, heights = sectioned}, {ui.h(100)}))
	one, _ := ui.headless_bounds(h, "line 1")
	two, _ := ui.headless_bounds(h, "line 2")
	testing.expect_value(t, one[1], 10)
	testing.expect_value(t, two[1], 50)
}

// The header of the section at the top stays there, pushed up as the
// next arrives; the list's own options still reach the list.
@(test)
a_list_keeps_its_sticky_rows_at_its_top :: proc(t: ^testing.T) {
	h := ui.headless(300, 100)
	defer ui.destroy(h)
	offset := ui.scroll()
	tall :: proc(r: ui.Row) -> f32 {return 40}
	ui.mount(h, ui.list({count = 40, row = lettered, offset = offset, overscan = 1, heights = tall, sticky = header}, {ui.h(100), ui.scrollbar()}))
	_, _, shown := ui.headless_scrollbar(h)
	testing.expect(t, shown, "the list takes its scrollbar")
	// Row 12 at the top: section 10's header over it.
	ui.set(offset, 500)
	ui.wait(h, 0)
	stuck, ok := ui.headless_bounds(h, "line 10")
	testing.expect(t, ok)
	testing.expect_value(t, stuck[1], 0)
	// Row 20 (the next header) 30 below the top: 10 of row 10 pushed off.
	ui.set(offset, 770)
	ui.wait(h, 0)
	stuck, _ = ui.headless_bounds(h, "line 10")
	testing.expect_value(t, stuck[1], -10)
}

@(private = "file")
widest: f32
@(private = "file")
estimated :: proc(r: ui.Row, width: f32) -> f32 {
	widest = max(widest, width)
	return width / 3
}

// Rows measured as shown stand at what `estimate` says until then, at
// the list's width: a wheel to its end goes further for rows estimated
// taller than `height`.
@(test)
a_measured_list_estimates_rows_not_shown :: proc(t: ^testing.T) {
	widest = 0
	ends: [2]f32
	for estimate, i in ([2]proc(r: ui.Row, width: f32) -> f32{nil, estimated}) {
		h := ui.headless(300, 100)
		defer ui.destroy(h)
		offset := ui.scroll()
		row :: proc(r: ui.Row) -> ui.Node {return ui.div({ui.h(20), ui.text({fmt.tprintf("line %d", r.index)})})}
		ui.mount(h, ui.list({count = 100, row = row, offset = offset, measured = true, estimate = estimate}, {ui.h(100)}))
		ui.wait(h, 0)
		if estimate != nil {
			first, _ := ui.headless_bounds(h, "line 0", 1)
			testing.expect_value(t, widest, first[2])
		}
		testing.expect(t, ui.wheel_over(h, "line 0", 0, 100000))
		ui.wait(h, 100)
		ends[i] = ui.get(offset)
	}
	testing.expect(t, ends[0] > 0)
	testing.expect(t, ends[1] > ends[0] + 1000, "rows estimated over 100 tall, not 20")
}

// `ui.map`: a width following a number, mapped and held within its range.
@(test)
a_style_follows_a_state_mapped :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	n, most := ui.state(f64(50)), ui.state(f64(110))
	ui.mount(h, ui.column({ui.div({ui.h(10), ui.mapped(.W, n, {0, 100}, {10, most}, clamp = true), ui.text({"bar"})})}))
	bar, _ := ui.headless_bounds(h, "bar", 1)
	testing.expect_value(t, bar[2], 60)
	ui.set(n, 500)
	ui.wait(h, 0)
	bar, _ = ui.headless_bounds(h, "bar", 1)
	testing.expect_value(t, bar[2], 110)
	ui.set(most, 210)
	ui.wait(h, 0)
	bar, _ = ui.headless_bounds(h, "bar", 1)
	testing.expect_value(t, bar[2], 210)
}
