// The platform area: the clipboard, links, badges and notifications, on a
// headless interface's stand-in.
package zgx_test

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
