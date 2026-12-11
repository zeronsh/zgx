// An Odin app's windows and embeds in a running app, as an app drives them:
// windows opened once it runs, a declared window and item windows closed as
// the person closes them, windows opened under the pointer, a web view's and
// a terminal's events. `odin test` runs tests off the main thread, where no
// app can run, so this is a program of its own: run.sh builds it and runs
// it offscreen (macOS `ZGX_OFFSCREEN=1`; elsewhere under Xvfb). It prints
// each check that failed and exits 1, or 0 when all passed.
package app_test

import "core:fmt"
import "core:os"
import "core:strings"
import ui "lib:zgx"

failures := 0
check :: proc(ok: bool, what: string, loc := #caller_location) {
	if !ok {
		failures += 1
		fmt.eprintfln("app_test: FAILED %v (line %v)", what, loc.line)
	}
}

Test :: struct {
	step, ticks, waited:  int,
	// Windows opened once it runs, declared, one for each item, and two
	// under the pointer.
	opened, declared_win: ui.Window_Id,
	item_10, item_20:     ui.Window_Id,
	near, far:            ui.Window_Id,
	freed:                int,
	declared_open:        ui.Bool,
	count:                ui.Int,
	closed:               [4]u64,
	closed_n:             int,
	declared, items:      ui.Declared_Window,
	// The page and the session the main window shows, and what they told.
	page:                 ui.Web,
	session:              ui.Term,
	web_title, message:   string,
	web_finished:         bool,
	web_failed:           string,
	term_title:           string,
	term_exit:            int,
	term_exited:          bool,
}
t: Test

// zgx-c's default build has web views on macOS (WKWebView) and Linux
// (WebKitGTK), not Windows (its `webview2` feature).
WEB_ENGINE :: ODIN_OS != .Windows
// Sets its title, then exits with 3: through /bin/sh, or cmd on Windows
// (whose title ConPTY sends as the same OSC sequence).
SESSION :: `cmd.exe /d /c title odin title& exit /b 3` when ODIN_OS == .Windows else `printf '\033]0;odin title\007'; exit 3`

PAGE :: `<!doctype html><title>odin page</title><body>page<script>window.zgx.postMessage({hello: "odin"})</script></body>`

hear_web :: proc(e: ui.Web_Event) {
	#partial switch e.kind {
	case .Title:
		if e.text != "" {t.web_title = strings.clone(e.text)}
	case .Message:
		t.message = strings.clone(e.text)
	case .Finished:
		t.web_finished = true
	case .Failed:
		t.web_failed = strings.clone(e.text)
	}
}
hear_term :: proc(e: ui.Term_Event) {
	#partial switch e.kind {
	case .Title:
		t.term_title = strings.clone(e.text)
	case .Exited:
		t.term_exited, t.term_exit = true, e.code
	}
}

build :: proc() -> ui.Node {
	t.declared_open = ui.state(false)
	t.count = ui.state(2)
	t.page = ui.web({profile = "ephemeral", messages = true})
	ui.on_web_event(t.page, hear_web)
	t.session = ui.term({command = SESSION})
	ui.on_term_event(t.session, hear_term)
	ui.every(50, tick)
	return ui.column({
		ui.text({"main"}),
		ui.webview({web = t.page, html = PAGE}, {ui.w(200), ui.h(100)}),
		ui.terminal(t.session, {ui.w(300), ui.h(100)}),
	})
}

opened_build :: proc(data: ^Test, w: ui.Window_Id) -> ui.Node {return ui.text({"opened"})}
opened_free :: proc(data: ^Test) {data.freed += 1}
declared_build :: proc(data: ^Test, w: ui.Window_Id) -> ui.Node {
	data.declared_win = w
	return ui.text({"declared"})
}
plain_build :: proc(w: ui.Window_Id) -> ui.Node {return ui.text({"placed"})}

item_key :: proc(index: int, _: rawptr) -> u64 {return u64(10 * (index + 1))}
item_window :: proc(key: u64, _: rawptr) -> ui.Window {
	return {title = "Ten" if key == 10 else "Twenty", width = 300, height = 200}
}
item_build :: proc(key: u64, w: ui.Window_Id, _: rawptr) -> ui.Node {
	if key == 10 {t.item_10 = w} else {t.item_20 = w}
	return ui.text({"item"})
}
// The person closed an item's window: the app lets the item go.
item_closed :: proc(key: u64, _: rawptr) {
	if t.closed_n < len(t.closed) {t.closed[t.closed_n] = key}
	t.closed_n += 1
	ui.set(t.count, 1)
}

// Where window `w`'s content is on the desktop, once it says.
placed :: proc(w: ui.Window_Id) -> (at: [2]i32, ok: bool) {
	b := ui.window_bounds(w) or_return
	return b.position.?
}

// Each tick, the next step once what the last asked for has come.
tick :: proc() -> bool {
	t.ticks += 1
	if t.ticks > 400 {
		check(false, fmt.tprintf("stuck at step %v", t.step))
		ui.quit()
		return false
	}
	switch t.step {
	case 0:
		// The app runs: a window opened now, a declared one, one for each
		// item, and two whose grab points (0, 0) and (40, 30) go under the
		// pointer.
		t.opened = ui.open_window(ui.Window{title = "Opened", width = 300, height = 200}, opened_build, &t, opened_free)
		check(t.opened != 0, "a window opens in a running app")
		t.declared = ui.window(t.declared_open, ui.Window{title = "Declared", width = 300, height = 200}, declared_build, &t)
		check(t.declared != 0, "a window is declared in a running app")
		t.items = ui.windows({count = t.count, key = item_key, window = item_window, build = item_build, on_close = item_closed})
		check(t.items != 0, "item windows follow a list in a running app")
		t.near = ui.open_window(ui.Window{title = "Near", width = 200, height = 100, under_pointer = [2]f64{0, 0}}, plain_build)
		t.far = ui.open_window(ui.Window{title = "Far", width = 200, height = 100, under_pointer = [2]f64{40, 30}}, plain_build)
	case 1:
		if !(ui.window_open(t.opened) && t.item_10 != 0 && t.item_20 != 0 && ui.window_open(t.item_10) && ui.window_open(t.item_20)) {return true}
		// (Its number is 0, the main window's, until it is built.)
		check(t.declared_win == 0, "a declared window is closed while its state is")
		ui.set(t.declared_open, true)
	case 2:
		if !(t.declared_win != 0 && ui.window_open(t.declared_win)) {return true}
		// Closed as its close button closes it: its state follows.
		ui.close_window(t.declared_win, ask = true)
	case 3:
		if ui.window_open(t.declared_win) {return true}
		check(!ui.get(t.declared_open), "a declared window the person closes sets its state false")
		ui.close_window(t.item_20, ask = true)
	case 4:
		if ui.window_open(t.item_20) {return true}
		check(t.closed_n == 1 && t.closed[0] == 20, fmt.tprintf("an item window the person closes calls on_close with its key once (%v: %v)", t.closed_n, t.closed))
		check(ui.window_open(t.item_10), "the other item's window stays")
		t.waited = 0
	case 5:
		// Let go by the app, the item's window doesn't come back.
		t.waited += 1
		if t.waited < 6 {return true}
		check(!ui.window_open(t.item_20) && t.closed_n == 1, "a closed item's window stays closed once the app lets the item go")
		ui.close_window(t.opened)
	case 6:
		if ui.window_open(t.opened) {return true}
		check(t.freed == 1, fmt.tprintf("an opened window's data is let go once as it closes (%v)", t.freed))
		t.waited = 0
	case 7:
		// Under the pointer: the content's top left is the pointer less the
		// grab point, in pixels, so the two differ by (40, 30) at the
		// display's scale.
		near, near_ok := placed(t.near)
		far, far_ok := placed(t.far)
		t.waited += 1
		if !(near_ok && far_ok) && t.waited < 40 {return true}
		check(near_ok && far_ok, "windows opened under the pointer say where they are")
		dx, dy := f64(near.x - far.x), f64(near.y - far.y)
		check(dx >= 40 && abs(dy - dx * 30 / 40) <= 1, fmt.tprintf("a window opens with its grab point under the pointer (near %v, far %v)", near, far))
		ui.close_window(t.near)
		ui.close_window(t.far)
		t.waited = 0
	case 8:
		// The page's events and the session's, as they come.
		t.waited += 1
		web_done := !WEB_ENGINE || (t.web_finished && t.message != "" && t.web_title != "") || t.web_failed != ""
		term_done := t.term_exited && t.term_title != ""
		if !(web_done && term_done) && t.waited < 200 {return true}
		if !WEB_ENGINE {
			fmt.eprintln("app_test: no web engine in this build; the page's events are not checked")
		} else {
			check(t.web_failed == "", fmt.tprintf("the page loads (%v)", t.web_failed))
			check(t.web_finished, "a page says it finished loading")
			check(t.web_title == "odin page", fmt.tprintf("a page's title reaches its handler (%q)", t.web_title))
			check(t.message == `{"hello":"odin"}`, fmt.tprintf("a page's message reaches its handler (%q)", t.message))
		}
		check(t.term_title == "odin title", fmt.tprintf("a session's title reaches its handler (%q)", t.term_title))
		check(t.term_exited && t.term_exit == 3, fmt.tprintf("a session's exit reaches its handler (%v, %v)", t.term_exited, t.term_exit))
		fmt.printfln("app_test: page %q %q, session %q exit %v", t.web_title, t.message, t.term_title, t.term_exit)
		ui.quit()
		return false
	}
	t.step += 1
	return true
}

main :: proc() {
	ran := ui.run(ui.Window{title = "app_test", width = 400, height = 300}, build, {keep_running = true})
	check(ran == 0, fmt.tprintf("the app runs (%v)", ran))
	check(t.step == 8, fmt.tprintf("every step ran (%v)", t.step))
	if failures > 0 {
		fmt.eprintfln("app_test: %v failed", failures)
		os.exit(1)
	}
	fmt.println("app_test: all passed")
}
