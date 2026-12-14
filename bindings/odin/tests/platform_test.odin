// The platform area: the clipboard, links, badges and notifications, on a
// headless interface's stand-in.
package zgx_test

import "core:fmt"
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

Notice_Clicks :: struct {
	chat, newer: int,
}
saved_notice_clicks: int

@(test)
a_notifications_click_runs_its_on_click :: proc(t: ^testing.T) {
	h := ui.headless()
	ui.mount(h, ui.text({"x"}))
	c := Notice_Clicks{}
	ui.notify("Ada", proc(_: ui.Notified, _: string, _: ^Notice_Clicks) {}, &c, body = "lunch?", tag = "chat-ada", on_click = proc(c: ^Notice_Clicks) {
		c.chat += 1
	})
	ui.notify("Saved", tag = "saved", on_click = proc() {saved_notice_clicks += 1})
	ui.click_notification(h, "chat-ada")
	ui.wait(h, 0)
	testing.expect_value(t, c.chat, 1)
	testing.expect_value(t, saved_notice_clicks, 0)
	ui.click_notification(h, "saved")
	ui.click_notification(h, "someone else's")
	ui.wait(h, 0)
	testing.expect_value(t, saved_notice_clicks, 1)
	testing.expect_value(t, c.chat, 1)
	// One with the same tag takes its clicks.
	ui.notify("Ada", proc(_: ui.Notified, _: string, _: ^Notice_Clicks) {}, &c, tag = "chat-ada", on_click = proc(c: ^Notice_Clicks) {
		c.newer += 1
	})
	ui.click_notification(h, "chat-ada")
	ui.wait(h, 0)
	testing.expect_value(t, c.chat, 1)
	testing.expect_value(t, c.newer, 1)
	ui.destroy(h)
	// The next interface listens again.
	h = ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.text({"x"}))
	ui.notify("Saved", tag = "saved", on_click = proc() {saved_notice_clicks += 1})
	ui.click_notification(h, "saved")
	ui.wait(h, 0)
	testing.expect_value(t, saved_notice_clicks, 2)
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
	grant_file := "odin-test-folder-grant" // beside the tests, which run from the root: target/ may be elsewhere
	defer os.remove(grant_file)
	// The stand-in's grant is the folder's path, as off macOS.
	testing.expect(t, ui.remember_folder("bindings/odin/tests", grant_file))
	folder, ok := ui.remembered_folder(grant_file)
	defer delete(folder)
	testing.expect(t, ok)
	testing.expect_value(t, folder, "bindings/odin/tests")
	ui.release_folder(folder)
	// Forgotten: none found, as with no grant kept at all.
	testing.expect(t, ui.forget_folder(grant_file))
	_, ok = ui.remembered_folder(grant_file)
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

@(private = "file")
Heard :: struct {
	opened:   int,
	messages: [dynamic]string,
	binary:   int,
	closed:   [dynamic]string,
}
@(private = "file")
heard: Heard

@(test)
a_socket_sends_hears_and_opens_again :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.text({"x"}))
	ui.echo_sockets(h)
	defer ui.echo_sockets(h, false)
	heard = {}
	defer {
		for m in heard.messages {delete(m)}
		for c in heard.closed {delete(c)}
		delete(heard.messages)
		delete(heard.closed)
	}
	on_open :: proc(_: rawptr) {heard.opened += 1}
	on_message :: proc(message: string, binary: bool, _: rawptr) {
		append(&heard.messages, strings.clone(message))
		if binary {heard.binary += 1}
	}
	on_close :: proc(error: string, _: rawptr) {append(&heard.closed, strings.clone(error))}
	s := ui.socket("wss://chat.example/room/1", {on_open = on_open, on_message = on_message, on_close = on_close, reconnect = {min = 10, max = 10, factor = 1, attempts = 3}})
	defer ui.release_socket(s)
	// Sent before it opens: it waits, then goes.
	testing.expect(t, ui.send(s, "early"))
	ui.wait(h, 0)
	testing.expect_value(t, ui.Socket_Status(ui.get(s.status)), ui.Socket_Status.Open)
	testing.expect_value(t, heard.opened, 1)
	testing.expect(t, ui.send(s, "\x00\x01", binary = true))
	ui.wait(h, 0)
	testing.expect_value(t, len(heard.messages), 2)
	if len(heard.messages) == 2 {
		testing.expect_value(t, heard.messages[0], "early")
		testing.expect_value(t, heard.messages[1], "\x00\x01")
	}
	testing.expect_value(t, heard.binary, 1)
	testing.expect_value(t, ui.get(s.buffered), 0)
	// The peer fails it: it says why, and opens again after its wait.
	ui.send(s, "fail")
	ui.wait(h, 0)
	testing.expect_value(t, ui.Socket_Status(ui.get(s.status)), ui.Socket_Status.Reconnecting)
	testing.expect_value(t, ui.get(s.attempt), 1)
	error, failed := ui.socket_error(s)
	defer delete(error)
	testing.expect(t, failed)
	testing.expect_value(t, error, "the peer failed")
	testing.expect_value(t, len(heard.closed), 1)
	if len(heard.closed) == 1 {testing.expect_value(t, heard.closed[0], "the peer failed")}
	ui.wait(h, 50)
	testing.expect_value(t, ui.Socket_Status(ui.get(s.status)), ui.Socket_Status.Open)
	testing.expect_value(t, heard.opened, 2)
	testing.expect_value(t, ui.get(s.attempt), 0)
	// Closed by the app: sends refused, until it opens it again.
	ui.close_socket(s)
	ui.wait(h, 0)
	testing.expect_value(t, ui.Socket_Status(ui.get(s.status)), ui.Socket_Status.Closed)
	testing.expect(t, !ui.send(s, "late"))
	ui.reconnect_socket(s)
	ui.wait(h, 0)
	testing.expect_value(t, ui.Socket_Status(ui.get(s.status)), ui.Socket_Status.Open)
	testing.expect_value(t, heard.opened, 3)
}

// The room a followed socket's URL reads, and what it heard: this test's
// alone.
@(private = "file")
socket_room: ui.Int
@(private = "file")
room_heard: struct {
	opened:   int,
	messages: [dynamic]string,
}

@(test)
a_socket_opens_again_where_its_url_proc_says :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.text({"x"}))
	ui.echo_sockets(h)
	defer ui.echo_sockets(h, false)
	room_heard = {}
	defer {
		for m in room_heard.messages {delete(m)}
		delete(room_heard.messages)
	}
	socket_room = ui.state_int(1)
	on_open :: proc(_: rawptr) {room_heard.opened += 1}
	on_message :: proc(message: string, _: bool, _: rawptr) {append(&room_heard.messages, strings.clone(message))}
	room_url :: proc(_: rawptr) -> string {return fmt.tprintf("wss://chat.example/room/%d", ui.get(socket_room))}
	s := ui.socket(room_url, {on_open = on_open, on_message = on_message})
	defer ui.release_socket(s)
	ui.send(s, "url")
	ui.wait(h, 0)
	testing.expect_value(t, room_heard.opened, 1)
	// The room changes: it opens again at once, at the new room's URL.
	ui.set(socket_room, 2)
	ui.wait(h, 0)
	testing.expect_value(t, room_heard.opened, 2)
	testing.expect_value(t, ui.Socket_Status(ui.get(s.status)), ui.Socket_Status.Open)
	ui.send(s, "url")
	ui.wait(h, 0)
	testing.expect_value(t, len(room_heard.messages), 2)
	if len(room_heard.messages) == 2 {
		testing.expect_value(t, room_heard.messages[0], "wss://chat.example/room/1")
		testing.expect_value(t, room_heard.messages[1], "wss://chat.example/room/2")
	}
}

// How the headless prompt answered: this test's alone.
prompt_answer: ui.Prompt_Response
prompt_why_len: int

@(test)
a_prompt_with_no_native_window_says_it_could_not_show :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({ui.text({"app"})}))
	prompt_answer, prompt_why_len = .Ok, 0
	ui.prompt({title = "Discard changes?", buttons = .Yes_No, level = .Warning}, proc(r: ui.Prompt_Response, why: string) {
		prompt_answer, prompt_why_len = r, len(why)
	})
	testing.expect_value(t, prompt_answer, ui.Prompt_Response.Failed)
	testing.expect(t, prompt_why_len > 0)
}

Clip_Heard :: struct {
	wrote, png: bool,
	told:       int,
	read:       ui.Bitmap,
}
clip_heard: Clip_Heard

// A 1×1 PNG.
ONE_PIXEL_PNG := [?]u8 {
	0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
	0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
	0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
	0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
	0x42, 0x60, 0x82,
}

// HTML, types of the app's own and images, each copy replacing the last.
@(test)
the_clipboard_holds_html_types_and_images :: proc(t: ^testing.T) {
	clip_heard = {}
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.text({"x"}))
	testing.expect(t, ui.clipboard_write_html("bold", "<b>bold</b>"))
	html, has_html := ui.clipboard_read_html(context.temp_allocator)
	testing.expect(t, has_html)
	testing.expect_value(t, html, "<b>bold</b>")
	text, _ := ui.clipboard_read(context.temp_allocator)
	testing.expect_value(t, text, "bold")

	// Text, HTML and a type of the app's own, in one change.
	testing.expect(t, ui.clipboard_write_content({text = "Ada", html = "<i>Ada</i>", types = {{"application/x-person", `{"name":"Ada"}`}}}))
	typed, has_type := ui.clipboard_read_type("application/x-person", context.temp_allocator)
	testing.expect(t, has_type)
	testing.expect_value(t, typed, `{"name":"Ada"}`)
	_, other := ui.clipboard_read_type("application/x-other", context.temp_allocator)
	testing.expect(t, !other)
	html, _ = ui.clipboard_read_html(context.temp_allocator)
	testing.expect_value(t, html, "<i>Ada</i>")
	// Plain text replaces them.
	testing.expect(t, ui.clipboard_write("plain"))
	_, has_html = ui.clipboard_read_html(context.temp_allocator)
	_, has_type = ui.clipboard_read_type("application/x-person", context.temp_allocator)
	testing.expect(t, !has_html && !has_type)

	// An image, written and read back off the thread.
	pixels: [2 * 3 * 4]u8
	b := ui.bitmap_rgba(2, 3, pixels[:])
	defer ui.release_bitmap(b)
	ui.clipboard_write_image(b, proc(ok: bool) {clip_heard.wrote = ok; clip_heard.told += 1})
	ui.wait(h, 0)
	testing.expect(t, clip_heard.wrote)
	ui.clipboard_read_image(proc(b: ui.Bitmap) {clip_heard.read = b; clip_heard.told += 1})
	ui.wait(h, 0)
	testing.expect(t, clip_heard.read != nil)
	if clip_heard.read != nil {
		w, ht := ui.bitmap_size(clip_heard.read)
		testing.expect(t, w == 2 && ht == 3)
		ui.release_bitmap(clip_heard.read)
	}
	// A PNG beside the text, in one change.
	testing.expect(t, ui.clipboard_write_content({text = "pic", types = {{"application/x-pic", "1"}}, image = ONE_PIXEL_PNG[:]}, proc(ok: bool) {clip_heard.png = ok; clip_heard.told += 1}))
	ui.wait(h, 0)
	testing.expect(t, clip_heard.png)
	text, _ = ui.clipboard_read(context.temp_allocator)
	testing.expect_value(t, text, "pic")
	clip_heard.read = nil
	ui.clipboard_read_image(proc(b: ui.Bitmap) {clip_heard.read = b; clip_heard.told += 1})
	ui.wait(h, 0)
	if clip_heard.read != nil {
		w, ht := ui.bitmap_size(clip_heard.read)
		testing.expect(t, w == 1 && ht == 1)
		ui.release_bitmap(clip_heard.read)
	} else {
		testing.fail_now(t, "the PNG's image wasn't on the clipboard")
	}
	testing.expect_value(t, clip_heard.told, 4)
	// Bytes that aren't a PNG's aren't asked.
	testing.expect(t, !ui.clipboard_write_content({text = "x", image = {1, 2, 3}}))
}

// What a document heard back from the platform, handed to its handlers.
Asking_Document :: struct {
	name:     string,
	notified: ui.Notified,
	answer:   ui.Prompt_Response,
	refused:  [dynamic]string,
}
refused_as :: proc(doc: ^Asking_Document, what, err: string) {
	if err != "" {append(&doc.refused, what)}
}

// Each platform call's `done` hears its own data back: two documents
// asking at once are told apart.
@(test)
platform_replies_come_back_with_their_data :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.text({"x"}))
	notes, plans := Asking_Document{name = "notes", notified = .Shown, answer = .Ok}, Asking_Document{name = "plans", notified = .Shown, answer = .Ok}
	defer delete(notes.refused)
	defer delete(plans.refused)
	ui.notify("Saved", proc(outcome: ui.Notified, _: string, doc: ^Asking_Document) {doc.notified = outcome}, &notes, body = "All changes")
	ui.open_files({title = "Open"}, proc(_: []string, err: string, doc: ^Asking_Document) {refused_as(doc, "open", err)}, &notes)
	ui.save_file({file_name = "plans.txt"}, proc(_: string, err: string, doc: ^Asking_Document) {refused_as(doc, "save", err)}, &plans)
	ui.open_folder({}, proc(_: string, err: string, doc: ^Asking_Document) {refused_as(doc, "folder", err)}, &plans)
	ui.prompt({title = "Discard changes?", buttons = .Yes_No}, proc(r: ui.Prompt_Response, _: string, doc: ^Asking_Document) {doc.answer = r}, &plans)
	ui.wait(h, 0)
	testing.expect_value(t, notes.notified, ui.Notified.Unsupported)
	testing.expect_value(t, plans.notified, ui.Notified.Shown)
	testing.expect_value(t, plans.answer, ui.Prompt_Response.Failed)
	testing.expect_value(t, notes.answer, ui.Prompt_Response.Ok)
	testing.expect_value(t, len(notes.refused), 1)
	testing.expect_value(t, len(plans.refused), 2)
	if len(plans.refused) == 2 {testing.expect(t, plans.refused[0] == "save" && plans.refused[1] == "folder")}
	// Outside a window's build these say no, as their plain forms do.
	testing.expect(t, !ui.on_close_request(proc(doc: ^Asking_Document) -> bool {return doc.name == ""}, &notes))
	testing.expect(t, !ui.on_window_closed(proc(doc: ^Asking_Document) {doc.name = ""}, &notes))
	ui.on_menu_action(proc(_: string, doc: ^Asking_Document) {doc.name = ""}, &plans)
	ui.on_menu_action(nil)
}
