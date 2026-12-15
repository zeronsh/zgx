// The windows area, headless: the window's states, its popups, host views,
// and what needs an app answering that none runs. (Windows opened, declared
// and one for each item run in an app: crates/zgx-c/tests/app_windows.rs,
// and as an Odin app drives them, tests/app/app_test.odin.)
package zgx_test

import "core:testing"
import ui "lib:zgx"

@(test)
a_headless_interface_is_the_main_window :: proc(t: ^testing.T) {
	testing.expect(t, ui.main_window() == 0)
	h := ui.headless(640, 480)
	main := ui.main_window()
	testing.expect(t, main != 0)
	testing.expect(t, ui.window_open())
	testing.expect(t, ui.window_active() != nil && ui.window_shown() != nil)
	width, height := ui.window_size()
	testing.expect_value(t, ui.get(width), 640)
	testing.expect_value(t, ui.get(height), 480)
	// Zoom: read and set.
	zoom := ui.window_zoom()
	testing.expect_value(t, ui.get(zoom), 1)
	ui.set(zoom, 1.5)
	testing.expect_value(t, ui.get(ui.window_zoom()), 1.5)
	// No title bar, no native bounds: not a desktop window.
	_, has_titlebar := ui.window_titlebar_area()
	testing.expect(t, !has_titlebar)
	_, has_info := ui.window_info()
	testing.expect(t, !has_info)
	ui.destroy(h)
	// Gone: its number does nothing.
	testing.expect(t, ui.main_window() == 0)
	testing.expect(t, !ui.window_open(main))
	testing.expect(t, ui.window_active(main) == nil)
}

@(test)
without_an_app_windows_and_menus_answer_none :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ok, why := ui.set_menus({{label = "File", entries = {ui.Menu_Item{label = "New", action = "new", keys = "cmd+n"}}}})
	testing.expect(t, !ok)
	testing.expect(t, why != "")
	testing.expect(t, ui.open_window(ui.Window{title = "Second"}, proc(_: ui.Window_Id) -> ui.Node {return ui.text({"second"})}) == 0)
	// A host view registered by no one, and the menu bar before menus: empty.
	ui.mount(h, ui.column({ui.text({"before"}), ui.host_view("nothing registered"), ui.app_menu_bar()}))
	testing.expect(t, ui.has_text(h, "before"))
	testing.expect(t, !ui.has_text(h, "File"))
}

@(test)
an_open_menu_is_among_the_windows_popups :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	open := ui.state(false)
	ui.mount(h, ui.menu(open, ui.text({"File"}), {ui.label("File"), ui.menu_item("New", {})}))
	testing.expect(t, ui.has_text(h, "File"))
	testing.expect_value(t, len(ui.window_popups()), 0)
	ui.set(open, true)
	testing.expect(t, ui.has_text(h, "New"))
	popups := ui.window_popups()
	testing.expect_value(t, len(popups), 1)
	if len(popups) == 1 {
		testing.expect_value(t, popups[0].kind, ui.Popup_Kind.Menu)
		testing.expect(t, popups[0].rect[2] > 0 && popups[0].rect[3] > 0)
	}
}

@(test)
an_issue_reaches_its_listeners_until_let_go :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	Heard :: struct {
		kinds: [4]ui.Issue_Kind,
		count: int,
		last:  [64]u8,
		len:   int,
	}
	heard: Heard
	l := ui.on_issue(proc(kind: ui.Issue_Kind, message: string, heard: ^Heard) {
		if heard.count < len(heard.kinds) {heard.kinds[heard.count] = kind}
		heard.count += 1
		heard.len = copy(heard.last[:], message)
	}, &heard)
	ui.report_issue("a glyph left out", .Degraded)
	ui.report_issue("the server refused the token")
	testing.expect_value(t, heard.count, 2)
	testing.expect(t, heard.kinds[0] == .Degraded && heard.kinds[1] == .Error)
	testing.expect_value(t, string(heard.last[:heard.len]), "the server refused the token")
	ui.release_issue_listener(l)
	ui.report_issue("unheard")
	testing.expect_value(t, heard.count, 2)
}

@(test)
closing_hooks_and_a_context_menu_need_a_window_being_built :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	// Outside a window's build (headless has none): refused.
	testing.expect(t, !ui.on_close_request(proc() -> bool {return false}))
	testing.expect(t, !ui.on_window_closed(proc() {}))
	// A headless window shows no native menu, and repaints as it is told.
	testing.expect(t, !ui.show_context_menu({ui.Menu_Item{label = "Copy", action = "copy"}}, 10, 10))
	ui.redraw_window()
	// A font in place of the families it holds, as load_font takes it.
	families, why := ui.replace_font(#load("../../../crates/zgx-desktop/assets/DejaVuSans.ttf"), context.temp_allocator)
	testing.expect_value(t, why, "")
	testing.expect(t, len(families) == 1 && families[0] == "DejaVu Sans")
	_, why = ui.replace_font(transmute([]u8)string("not a font"))
	testing.expect(t, why != "")
}
