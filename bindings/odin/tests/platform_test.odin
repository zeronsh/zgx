// The platform area: the clipboard, links, badges and notifications, on a
// headless interface's stand-in.
package zgx_test

import "core:os"
import "core:strings"
import "core:testing"
import ui "lib:zgx"

@(test)
the_clipboard_holds_what_was_written :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.text({"x"}))
	_, had := ui.clipboard_read()
	testing.expect(t, !had)
	testing.expect(t, ui.clipboard_write("copied ✓"))
	text, ok := ui.clipboard_read()
	defer delete(text)
	testing.expect(t, ok)
	testing.expect_value(t, text, "copied ✓")
	testing.expect(t, ui.open_url("https://example.com"))
	testing.expect(t, ui.badge(3))
	testing.expect(t, ui.badge(0))
}

notified: ui.Notified = .Shown
notified_heard: bool

@(test)
a_notification_says_how_it_went :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.text({"x"}))
	ui.notify("Saved", "All changes", done = proc(outcome: ui.Notified, why: string) {
		notified, notified_heard = outcome, true
	})
	ui.wait(h, 0)
	testing.expect(t, notified_heard)
	// The stand-in shows none: zgx's default for a host without them.
	testing.expect_value(t, notified, ui.Notified.Unsupported)
}

dialog_paths: int
// Whether each said it has no dialogs (what it said is lent for the call).
dialog_refused, save_refused: bool

@(test)
a_file_dialog_tells_why_it_could_not_ask :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.text({"x"}))
	dialog_paths = -1
	ui.open_files({title = "Open", filters = {{"Images", {"png", "jpg"}}}, multiple = true}, proc(paths: []string, err: string) {
		dialog_paths, dialog_refused = len(paths), err == "no file dialogs here (headless)"
	})
	ui.save_file({file_name = "notes.txt"}, proc(path: string, err: string) {
		save_refused = path == "" && err == "no file dialogs here (headless)"
	})
	ui.wait(h, 0)
	// The stand-in has no dialogs: each says so.
	testing.expect_value(t, dialog_paths, 0)
	testing.expect(t, dialog_refused)
	testing.expect(t, save_refused)
}

Opened :: struct {
	calls:       int,
	file_ok:     bool,
	url_ok:      bool,
	file_count:  int,
	url_count:   int,
}

@(test)
every_open_handler_hears_what_the_app_is_asked_to_open :: proc(t: ^testing.T) {
	heard :: proc(files, urls: []string, o: ^Opened) {
		o.calls += 1
		o.file_count, o.url_count = len(files), len(urls)
		o.file_ok = len(files) == 1 && files[0] == "/tmp/notes and more.txt"
		o.url_ok = len(urls) == 1 && urls[0] == "zgx-notes://thread/42"
	}
	// Before any handler: it waits for the first.
	ui.open_urls("file:///tmp/notes%20and%20more.txt", "zgx-notes://thread/42")
	app, router := Opened{}, Opened{}
	a := ui.on_open(heard, &app)
	testing.expect_value(t, app.calls, 1)
	testing.expect(t, app.file_ok && app.url_ok)
	b := ui.on_open(heard, &router)
	testing.expect_value(t, router.calls, 0)
	// Both hear what comes next.
	ui.open_urls("zgx-notes://thread/42")
	testing.expect_value(t, app.calls, 2)
	testing.expect_value(t, router.calls, 1)
	testing.expect(t, router.url_ok && router.file_count == 0)
	testing.expect(t, ui.release_opener(a))
	testing.expect(t, !ui.release_opener(a))
	ui.open_urls("zgx-notes://thread/42")
	testing.expect_value(t, app.calls, 2)
	testing.expect_value(t, router.calls, 2)
	testing.expect(t, ui.release_opener(b))
}

System_Seen :: struct {
	prefers: bit_set[ui.Preference;u32],
	held:    bit_set[ui.Held;u32],
	runs:    int,
}

@(test)
the_systems_settings_and_held_keys_are_followed :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	seen := System_Seen{}
	e := ui.effect(proc(s: ^System_Seen) {
			s.runs += 1
			s.prefers, s.held = ui.prefers(), ui.modifiers()
		}, &seen)
	defer ui.release_effect(e)
	ui.mount(h, ui.text({"x"}))
	testing.expect_value(t, seen.runs, 1)
	testing.expect(t, seen.prefers == {} && seen.held == {})
	ui.report_system(h, {.Reduced_Motion, .Reduced_Transparency}, {.Meta})
	ui.wait(h, 0)
	testing.expect(t, seen.prefers == {.Reduced_Motion, .Reduced_Transparency})
	testing.expect(t, seen.held == {.Meta})
	// The window lost focus: none held.
	ui.report_system(h, {.Reduced_Motion, .Reduced_Transparency}, {})
	ui.wait(h, 0)
	testing.expect(t, seen.held == {})
}

@(test)
a_folder_kept_is_found_on_a_later_run :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.text({"x"}))
	grant_file := "target/odin-test-folder-grant"
	defer os.remove(grant_file)
	// The stand-in's grant is the folder's path, as off macOS.
	testing.expect(t, ui.keep_folder("bindings/odin/tests", grant_file))
	folder, ok := ui.kept_folder(grant_file)
	defer delete(folder)
	testing.expect(t, ok)
	testing.expect_value(t, folder, "bindings/odin/tests")
	ui.release_folder(folder)
	// Forgotten: none found, as with no grant kept at all.
	testing.expect(t, ui.forget_folder(grant_file))
	_, ok = ui.kept_folder(grant_file)
	testing.expect(t, !ok)
}

@(private = "file")
Saving :: struct {
	saved:    [dynamic]string,
	finished: int,
	done:     [dynamic]string,
}
@(private = "file")
saving: Saving

@(test)
a_download_asks_where_to_save_it :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.text({"x"}))
	saving = {}
	defer {
		for s in saving.saved {delete(s)}
		for s in saving.done {delete(s)}
		delete(saving.saved)
		delete(saving.done)
	}
	saved :: proc(path: string) {append(&saving.saved, strings.clone(path))}
	status :: proc(state: ui.Download_State, received: u64, total: i64, error: string) {
		if state == .Finished {saving.finished += 1}
	}
	done :: proc(path: string) {append(&saving.done, strings.clone(path))}
	// The person takes the name the dialog suggests: the download's.
	ui.answer_saves_in(h, "target/downloads")
	ui.ask_download(ui.test_download("https://example.com/r", "report.pdf", "application/pdf", saved), status = status, done = done)
	ui.wait(h, 0)
	// A name of the app's own instead; then the person cancels.
	ui.ask_download(ui.test_download("https://example.com/r", "report.pdf", "application/pdf", saved), {file_name = "mine.pdf"}, done = done)
	ui.wait(h, 0)
	ui.answer_saves_in(h, "")
	ui.ask_download(ui.test_download("https://example.com/r", "report.pdf", "application/pdf", saved), done = done)
	ui.wait(h, 0)
	testing.expect_value(t, len(saving.saved), 3)
	testing.expect_value(t, len(saving.done), 3)
	if len(saving.saved) == 3 && len(saving.done) == 3 {
		testing.expect_value(t, saving.saved[0], "target/downloads/report.pdf")
		testing.expect_value(t, saving.saved[1], "target/downloads/mine.pdf")
		testing.expect_value(t, saving.saved[2], "")
		testing.expect_value(t, saving.done[0], "target/downloads/report.pdf")
		testing.expect_value(t, saving.done[2], "")
	}
	testing.expect_value(t, saving.finished, 1)
}
