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
