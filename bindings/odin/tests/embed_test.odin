// The embed area: terminals, web views and sessions. Headless there is no
// platform terminal or web engine: a terminal or a page shows nothing, says
// nothing yet, and takes what it is told without one, and what needs an
// engine says so. A session runs a real shell's command.
package zgx_test

import "core:strings"
import "core:testing"
import "core:time"
import ui "lib:zgx"

heard_term: [dynamic]ui.Term_Event_Kind
hear_term :: proc(e: ui.Term_Event) {append(&heard_term, e.kind)}

@(test)
a_terminal_session_before_its_platform_terminal :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	shell := ui.term({cwd = "~", env = {{"ZGX_TEST", "1"}}})
	other := ui.term({command = "true"})
	defer ui.release_term(other)
	ui.mount(h, ui.column({ui.terminal(shell, {ui.grow(1)}), ui.text({"below"})}))
	testing.expect(t, ui.has_text(h, "below"))
	testing.expect(t, ui.term_id(shell) != ui.term_id(other))
	testing.expect_value(t, ui.term_title(shell), "")
	testing.expect_value(t, ui.term_pwd(shell), "")
	testing.expect_value(t, ui.term_pid(shell), 0)
	_, exited := ui.term_exited(shell)
	testing.expect(t, !exited)
	_, progress := ui.term_progress(shell)
	testing.expect(t, !progress)
	_, status := ui.term_status(shell)
	testing.expect(t, !status)
	_, pointer := ui.term_pointer(shell)
	testing.expect(t, !pointer)
	_, pixels := ui.term_snapshot(shell)
	testing.expect(t, !pixels)
	testing.expect(t, !ui.term_focused(shell))
	testing.expect(t, !ui.term_bell(shell))
	testing.expect(t, !ui.term_needs_confirm(shell))
	// Told with no platform terminal: kept for one, or dropped.
	ui.focus_term(shell)
	ui.term_input(shell, "ls\n")
	ui.term_paste(shell, "echo hi")
	ui.term_binding(shell, "clear_screen")
	ui.blur_term(shell)
	ui.on_term_event(shell, hear_term)
	ui.on_term_event(shell, nil)
	testing.expect_value(t, len(heard_term), 0)
	ui.mount(h, ui.text({"gone"}))
	ui.release_term(shell)
	testing.expect(t, ui.has_text(h, "gone"))
}

@(test)
a_terminal_palette_numbers_its_colours_as_programs_do :: proc(t: ^testing.T) {
	p := ui.Term_Palette {
		foreground = 0xdcdfe4,
		background = 0x16181c,
		cursor     = 0xff0000,
	}
	p.ansi[1] = 0xcc6666
	testing.expect_value(t, ui.term_palette_color(p, 1), 0xcc6666)
	// The cube: 16 black, then 40 a level up from 55; 231 white.
	testing.expect_value(t, ui.term_palette_color(p, 16), 0x000000)
	testing.expect_value(t, ui.term_palette_color(p, 17), 0x00005f)
	testing.expect_value(t, ui.term_palette_color(p, 196), 0xff0000)
	testing.expect_value(t, ui.term_palette_color(p, 231), 0xffffff)
	// Greys from 8 in tens.
	testing.expect_value(t, ui.term_palette_color(p, 232), 0x080808)
	testing.expect_value(t, ui.term_palette_color(p, 255), 0xeeeeee)
	testing.expect_value(t, ui.term_palette_color(p, 256), 0xdcdfe4)
	testing.expect_value(t, ui.term_palette_color(p, 257), 0x16181c)
	testing.expect_value(t, ui.term_palette_color(p, 258), 0xff0000)
	// Dim: two thirds of each channel.
	testing.expect_value(t, ui.term_palette_color(p, 260), 0x884444)
	testing.expect_value(t, ui.term_palette_color(p, 267), 0xdcdfe4)
	testing.expect_value(t, ui.term_palette_color(p, 268), 0x929498)
	testing.expect_value(t, ui.term_palette_color(p, 999), 0xdcdfe4)
}

web_failed: string
hear_web_failure :: proc(ok: bool, text: string) {
	if !ok {web_failed = strings.clone(text, context.temp_allocator)}
}
snapshot_failed: bool
hear_snapshot :: proc(ok: bool, _: ui.Pixels, _: string) {snapshot_failed = !ok}

@(test)
a_page_before_its_engine :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	page := ui.web({profile = "ephemeral", messages = false})
	defer ui.release_web(page)
	url := ui.state("https://example.com/")
	ui.mount(h, ui.column({ui.webview({web = page, src = url}, {ui.grow(1)}), ui.text({"under"})}))
	testing.expect(t, ui.has_text(h, "under"))
	testing.expect_value(t, ui.web_title(page), "")
	testing.expect(t, !ui.web_loading(page))
	testing.expect(t, !ui.web_can_go_back(page))
	_, failed := ui.web_error(page)
	testing.expect(t, !failed)
	_, themed := ui.web_theme_color(page)
	testing.expect(t, !themed)
	_, pointer := ui.web_pointer(page)
	testing.expect(t, !pointer)
	// No engine: what needs one says so, at once.
	testing.expect(t, !ui.web_reload_ignoring_cache(page))
	testing.expect(t, !ui.web_edit(page, .Select_All))
	web_failed = ""
	ui.web_clear_site_data(page, "https://example.com/", hear_web_failure)
	testing.expect(t, web_failed != "")
	snapshot_failed = false
	ui.web_snapshot(page, hear_snapshot)
	testing.expect(t, snapshot_failed)
	// Told, kept for an engine or dropped.
	ui.web_load(page, "https://example.org/")
	ui.web_zoom(page, 1.25)
	ui.web_back(page)
	ui.on_web_event(page, nil)
	ui.on_web_download(page, nil)
	other := ui.web()
	testing.expect(t, ui.web_id(other) != ui.web_id(page))
	ui.mount(h, ui.webview({web = other, html = "<p>hi</p>"}))
	ui.release_web(other)
}

session_woken: bool
wake_session :: proc() {session_woken = true}
session_titles: [dynamic]string
hear_session :: proc(e: ui.Session_Event) {
	if e.kind == .Title {append(&session_titles, strings.clone(e.text, context.temp_allocator))}
}

@(test)
a_session_runs_its_command_and_shows_what_it_wrote :: proc(t: ^testing.T) {
	s, error, ok := ui.spawn_session({command = "printf '\\033]2;built\\007hello from odin'; exit 3"}, {columns = 40, rows = 5}, wake_session)
	testing.expectf(t, ok, "spawned: %s", error)
	if !ok {return}
	defer ui.release_session(s)
	testing.expect_value(t, ui.session_size(s), ui.Grid_Size{columns = 40, rows = 5})
	testing.expect(t, ui.session_pid(s) != 0)
	code, exited := 0, false
	for _ in 0 ..< 500 {
		code, exited = ui.session_exited(s)
		if exited && strings.contains(ui.session_screen(s), "hello") {break}
		time.sleep(10 * time.Millisecond)
	}
	testing.expect(t, exited)
	testing.expect_value(t, code, 3)
	testing.expect(t, strings.has_prefix(ui.session_screen(s), "hello from odin"))
	testing.expect(t, session_woken)
	ui.session_events(s, hear_session)
	testing.expect_value(t, len(session_titles), 1)
	if len(session_titles) == 1 {testing.expect_value(t, session_titles[0], "built")}
	delete(session_titles)
	ui.session_resize(s, {columns = 20, rows = 3})
	testing.expect_value(t, ui.session_size(s).columns, 20)
	ui.session_set_palette(s, {foreground = 0xffffff})
}

served: [dynamic]string
serve_app :: proc(r: ui.Scheme_Request, answer: ui.Scheme_Answer) {
	append(&served, strings.clone(r.url, context.temp_allocator))
	if strings.has_suffix(r.url, "missing") {
		ui.scheme_fail(answer)
		return
	}
	ui.scheme_respond(answer, 200, transmute([]u8)string("<p>served</p>"), "Content-Type: text/html")
}
web_found: int
hear_found :: proc(found: bool, matches: int) {web_found = matches if found else -2}
only_links :: proc(n: ui.Navigation) -> bool {return n.kind == .Link && n.main_frame}

// A page made with scripts and a scheme it serves; before its engine,
// find finds nothing and its history is empty.
@(test)
a_page_takes_scripts_schemes_and_a_navigation_policy :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	page := ui.web({profile = "ephemeral", scripts = {{source = "window.a = 1"}, {source = "window.b = 2", main_frame_only = true}}, schemes = {{"myapp", serve_app}}})
	defer ui.release_web(page)
	ui.mount(h, ui.column({ui.webview({web = page, html = "<img src='myapp://logo'>"}, {ui.grow(1)}), ui.text({"under"})}))
	testing.expect(t, ui.has_text(h, "under"))
	web_found = 99
	ui.web_find(page, "zgx", hear_found)
	testing.expect_value(t, web_found, -2)
	testing.expect_value(t, len(ui.web_history(page)), 0)
	testing.expect_value(t, len(ui.web_history(page, forward = true)), 0)
	ui.web_navigation_policy(page, only_links)
	ui.web_navigation_policy(page, nil)
	// Told, kept for an engine or dropped.
	ui.web_print(page)
	ui.web_clear_find(page)
	ui.web_go_to_history(page, -1)
}
