// The events area: handlers given an `Event`, and input flags.
package zgx_test

import "core:testing"
import ui "lib:zgx"

Heard :: struct {
	presses, releases, mounts, resizes: int,
	hovered:                            bool,
	clicks:                             int,
	width:                              f32,
	local_x:                            f32,
}

heard_press :: proc(e: ui.Event, data: rawptr) -> bool {
	h := cast(^Heard)data
	h.presses += 1
	h.clicks = e.clicks
	h.local_x = e.local_x
	return false
}
heard_release :: proc(e: ui.Event, data: rawptr) -> bool {(cast(^Heard)data).releases += 1; return false}
heard_hover :: proc(e: ui.Event, data: rawptr) -> bool {(cast(^Heard)data).hovered = .On in e.held; return false}
heard_mount :: proc(e: ui.Event, data: rawptr) -> bool {(cast(^Heard)data).mounts += 1; return false}
heard_resize :: proc(e: ui.Event, data: rawptr) -> bool {
	h := cast(^Heard)data
	h.resizes += 1
	h.width = e.width
	return false
}

@(test)
pointer_mount_and_resize_handlers_hear_their_events :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	heard: Heard
	ui.mount(h, ui.column({
		ui.button({
			ui.w(120), ui.focusable(), ui.focus_on_press(false),
			ui.on_press(heard_press, &heard),
			ui.on_release(heard_release, &heard),
			ui.on_hover(heard_hover, &heard),
			ui.on_mount(heard_mount, &heard),
			ui.on_resize(heard_resize, &heard),
			"target",
		}),
	}))
	testing.expect_value(t, heard.mounts, 1)
	testing.expect(t, ui.hover_over(h, "target"))
	testing.expect(t, heard.hovered)
	testing.expect(t, ui.click(h, "target"))
	testing.expect_value(t, heard.presses, 1)
	testing.expect_value(t, heard.releases, 1)
	testing.expect_value(t, heard.clicks, 1)
	testing.expect(t, heard.local_x >= 0 && heard.local_x <= 120)
	testing.expect_value(t, heard.resizes, 1)
	testing.expect_value(t, heard.width, 120)
}

Seen :: struct {
	told: int,
	on:   bool,
}

@(test)
on_visible_tells_as_it_scrolls_into_view_and_out :: proc(t: ^testing.T) {
	h := ui.headless(400, 300)
	defer ui.destroy(h)
	at := ui.scroll_state(0)
	seen := Seen{}
	ui.mount(h, ui.scroll({
		ui.offset(at),
		ui.h(300),
		ui.column({
			ui.h(1000),
			ui.text({"far down"}),
		}),
		ui.text({ui.on_visible(proc(e: ui.Event, data: rawptr) -> bool {
				s := cast(^Seen)data
				s.told += 1
				s.on = .On in e.held
				return false
			}, &seen), "below"}),
	}))
	ui.wait(h, 0)
	// Its first layout's answer: out of view, below the fold.
	testing.expect_value(t, seen.told, 1)
	testing.expect(t, !seen.on)
	ui.set(at, 900)
	ui.wait(h, 2)
	testing.expect_value(t, seen.told, 2)
	testing.expect(t, seen.on)
	ui.set(at, 0)
	ui.wait(h, 2)
	testing.expect_value(t, seen.told, 3)
	testing.expect(t, !seen.on)
}
