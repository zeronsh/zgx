// The system's services, as the interface shown has them: the clipboard,
// links, notifications and the icon's badge (Luau's `ui.clipboard`,
// `ui.notify`, `ui.badge`; Rust's `Platform`). A headless interface's
// stand-in keeps a clipboard of its own and shows nothing.
//
//	ui.clipboard_write("copied")
//	text, ok := ui.clipboard_read()
//	defer delete(text)
//
// This area's numbers are `generated_platform.odin`'s, its C functions
// `crates/zgx-c/src/platform.rs`'s (declared in foreign.odin, whose
// `foreign import` is its file's alone), its
// views `zgx_script::native::areas::platform`'s; what it still lacks of Luau's
// API is `bindings/odin/parity/platform.txt`'s.
package zgx

import "base:intrinsics"
import "base:runtime"
import "core:os"
import "core:strconv"
import "core:strings"

@(private)
Raw_Text_Fn :: #type proc "c" (data: rawptr, user: rawptr, at: [^]u8, len: uint)
@(private)
Raw_Notified :: #type proc "c" (data: rawptr, user: rawptr, outcome: u32, why: [^]u8, why_len: uint)

@(private)
Read_Into :: struct {
	text:      string,
	allocator: runtime.Allocator,
}

@(private)
read_into :: proc "c" (data: rawptr, _: rawptr, at: [^]u8, len: uint) {
	context = handler_context
	into := cast(^Read_Into)data
	into.text = strings.clone(string(at[:len]), into.allocator)
}

// The clipboard's text, made with `allocator`; not ok when it holds none.
clipboard_read :: proc(allocator := context.allocator) -> (text: string, ok: bool) {
	into := Read_Into{allocator = allocator}
	ok = zgx_clipboard_read(read_into, &into, nil)
	return into.text, ok
}
// A file as Luau's `File` is: its path, its name, its size in bytes (0
// for a folder) and its media type by extension ("" when not known).
File :: struct {
	path, name: string,
	size:       i64,
	media_type: string,
}
@(private)
Raw_File :: struct {
	path, name: Raw_Str,
	size:       u64,
	media_type: Raw_Str,
}
@(private)
Raw_Files_Fn :: #type proc "c" (data: rawptr, user: rawptr, files: [^]Raw_File, count: uint)
// A file as zgx lends it, its strings lent with it.
@(private)
file_of :: proc(r: Raw_File) -> File {
	return {string(r.path.at[:r.path.len]), string(r.name.at[:r.name.len]), i64(r.size), string(r.media_type.at[:r.media_type.len])}
}
@(private)
Files_Into :: struct {
	files:     []File,
	allocator: runtime.Allocator,
}
@(private)
files_into :: proc "c" (data: rawptr, _: rawptr, files: [^]Raw_File, count: uint) {
	context = handler_context
	into := cast(^Files_Into)data
	into.files = make([]File, count, into.allocator)
	for &f, i in into.files {
		lent := file_of(files[i])
		f = lent
		f.path = strings.clone(lent.path, into.allocator)
		f.name = strings.clone(lent.name, into.allocator)
		f.media_type = strings.clone(lent.media_type, into.allocator)
	}
}
// The files on the clipboard (a file manager's copy), made with
// `allocator`; none when it holds none.
clipboard_files :: proc(allocator := context.allocator) -> []File {
	into := Files_Into{allocator = allocator}
	zgx_clipboard_files(files_into, &into, nil)
	return into.files
}
// Puts `text` on the clipboard; whether it took it.
clipboard_write :: proc(text: string) -> bool {return zgx_clipboard_write(raw_data(text), uint(len(text)))}
// The clipboard's HTML, its rich form (a browser's or a word processor's
// copy), made with `allocator`; not ok when it holds none.
clipboard_read_html :: proc(allocator := context.allocator) -> (html: string, ok: bool) {
	into := Read_Into{allocator = allocator}
	ok = zgx_clipboard_read_html(read_into, &into, nil)
	return into.text, ok
}
// The clipboard's text of `mime`, a type of an app's own (a
// `clipboard_write_content`'s, or a web page's copy), made with
// `allocator`; not ok when it holds none.
clipboard_read_type :: proc(mime: string, allocator := context.allocator) -> (text: string, ok: bool) {
	into := Read_Into{allocator = allocator}
	ok = zgx_clipboard_read_type(raw_data(mime), uint(len(mime)), read_into, &into, nil)
	return into.text, ok
}
// Puts `text` on the clipboard with `html`, its rich form, where the
// platform takes both; whether it took them.
clipboard_write_html :: proc(text, html: string) -> bool {return zgx_clipboard_write_html(raw_str(text), raw_str(html))}
// What goes on the clipboard in one change (Luau's `ui.clipboard.write
// { text, html, types, image }`, and a copy handler's answer): its text,
// its HTML where given, types of the app's own (a MIME type and its text,
// which a web page's paste reads as another page's copy put them), and an
// image, a PNG's bytes, pasted where an image goes.
Clipboard_Content :: struct {
	text, html: string,
	types:      []Clipboard_Type,
	image:      []u8,
}
Clipboard_Type :: struct {
	mime, text: string,
}
@(private)
Raw_Clipboard :: struct {
	text, html: Raw_Str,
	has_html:   bool,
	types:      [^]Raw_Str,
	type_count: uint,
	image:      [^]u8,
	image_len:  uint,
}
// Puts `c` on the clipboard in one change: whether it took it. With an
// image, it goes off the thread (as a platform pasting images decoded
// decodes it): `done` hears whether it went, the return saying whether it
// was asked (not for bytes that aren't a PNG's).
clipboard_write_content :: proc(c: Clipboard_Content, done: proc(ok: bool) = nil) -> bool {
	types := make([]Raw_Str, 2 * len(c.types), context.temp_allocator)
	for t, i in c.types {types[2 * i], types[2 * i + 1] = raw_str(t.mime), raw_str(t.text)}
	raw := Raw_Clipboard{raw_str(c.text), raw_str(c.html), len(c.html) > 0, raw_data(types), uint(len(c.types)), raw_data(c.image), uint(len(c.image))}
	return zgx_clipboard_write_content(&raw, clipboard_done if done != nil else nil, rawptr(done), nil)
}
// The clipboard's image (a screenshot, an image editor's copy), decoded
// off the thread: `done` hears it (the app's, until `release_bitmap`), or
// nil where it holds none.
clipboard_read_image :: proc(done: proc(b: Bitmap)) {
	zgx_clipboard_read_image(proc "c" (data, _: rawptr, bitmap: rawptr) {
		context = handler_context
		(cast(proc(_: Bitmap))data)(Bitmap(bitmap))
	}, rawptr(done), nil)
}
// Puts `b` (still the app's) on the clipboard as the platform's apps paste
// images, encoded off the thread: `done` hears whether it went.
clipboard_write_image :: proc(b: Bitmap, done: proc(ok: bool) = nil) {
	zgx_clipboard_write_image(rawptr(b), clipboard_done if done != nil else proc "c" (_, _: rawptr, _: bool) {}, rawptr(done), nil)
}
@(private)
clipboard_done :: proc "c" (data, _: rawptr, ok: bool) {
	context = handler_context
	(cast(proc(_: bool))data)(ok)
}

// Opens `url` in the system's browser, or what opens it; whether the
// system took it.
open_url :: proc(url: string) -> bool {return zgx_open_url(raw_data(url), uint(len(url)))}

// A count on the app's icon (the Dock's, the taskbar's); 0 takes it off.
// Whether the system shows one.
badge_count :: proc(n: int) -> bool {
	if n == 0 {return zgx_badge(nil, 0)}
	buf: [24]u8
	s := strings.builder_from_bytes(buf[:])
	strings.write_int(&s, n)
	text := strings.to_string(s)
	return zgx_badge(raw_data(text), uint(len(text)))
}
// Text on the app's icon; "" takes it off.
badge_text :: proc(text: string) -> bool {return zgx_badge(raw_data(text), uint(len(text)))}
badge :: proc {
	badge_count,
	badge_text,
}

// How a notification went.
Notified :: enum u32 {
	Shown,
	// This host or system shows none (a headless interface; macOS outside
	// an app bundle).
	Unsupported,
	// The person said no.
	Denied,
	Failed,
}
@(private)
call_notified :: proc "c" (data: rawptr, user: rawptr, outcome: u32, why: [^]u8, why_len: uint) {
	context = handler_context
	(cast(proc(_: Notified, _: string))data)(Notified(outcome), string(why[:why_len]))
}
@(private)
call_notified_data :: proc "c" (data: rawptr, user: rawptr, outcome: u32, why: [^]u8, why_len: uint) {
	context = handler_context
	(cast(proc(_: Notified, _: string, _: rawptr))data)(Notified(outcome), string(why[:why_len]), user)
}
@(private)
call_clicked :: proc "c" (data: rawptr, _: rawptr) {
	context = handler_context
	(cast(proc())data)()
}
@(private)
call_clicked_data :: proc "c" (data: rawptr, user: rawptr) {
	context = handler_context
	(cast(proc(_: rawptr))data)(user)
}
@(private)
notifications_made: int
// `tag`, or one of its own (in `buf`) for a notification without one.
@(private)
clicked_tag :: proc(tag: string, buf: []u8) -> string {
	if tag != "" {return tag}
	n := intrinsics.atomic_add(&notifications_made, 1) + 1
	prefix := "zgx-notification-"
	copy(buf, prefix)
	return string(buf[:len(prefix) + len(strconv.write_int(buf[len(prefix):], i64(n), 10))])
}
// Shows a system notification: `title` in bold, `body` under it; one with
// the same `tag` replaces it. `done` (if any) hears how it went once the
// system has it, and why not (the text lent for the call); `on_click` (if
// any) runs when the person clicks it, the app brought forward first, as
// long as the app runs: open the conversation it is about. With `data`,
// each is handed it back.
notify :: proc {notify_plain, notify_data}
notify_plain :: proc(title: string, body := "", tag := "", done: proc(outcome: Notified, why: string) = nil, on_click: proc() = nil) {
	buf: [40]u8
	tag := tag
	if on_click != nil {
		tag = clicked_tag(tag, buf[:])
		zgx_notification_clicked(raw_data(tag), uint(len(tag)), call_clicked, rawptr(on_click), nil)
	}
	zgx_notify(
		raw_data(title),
		uint(len(title)),
		raw_data(body),
		uint(len(body)),
		raw_data(tag),
		uint(len(tag)),
		call_notified if done != nil else nil,
		rawptr(done),
		nil,
	)
}
notify_data :: proc(
	title: string,
	done: proc(outcome: Notified, why: string, data: ^$T),
	data: ^T,
	body := "",
	tag := "",
	on_click: proc(data: ^T) = nil,
) {
	buf: [40]u8
	tag := tag
	if on_click != nil {
		tag = clicked_tag(tag, buf[:])
		zgx_notification_clicked(raw_data(tag), uint(len(tag)), call_clicked_data, rawptr(on_click), data)
	}
	zgx_notify(
		raw_data(title),
		uint(len(title)),
		raw_data(body),
		uint(len(body)),
		raw_data(tag),
		uint(len(tag)),
		call_notified_data if done != nil else nil,
		rawptr(done),
		data,
	)
}

// File dialogs: what one shows. Empty texts are none; a filter's
// extensions go without the dot.
//
//	ui.open_files({title = "Open", filters = {{"Images", {"png", "jpg"}}}, multiple = true},
//		proc(paths: []string, err: string) {for p in paths {fmt.println(p)}})
File_Filter :: struct {
	name:       string,
	extensions: []string,
}
Picker :: struct {
	title:     string,
	// Where it opens.
	directory: string,
	// The name a save suggests.
	file_name: string,
	filters:   []File_Filter,
	// An open dialog picks several files.
	multiple:  bool,
}

@(private)
Raw_Str :: struct {
	at:  [^]u8,
	len: uint,
}
@(private)
Raw_Filter :: struct {
	name, extensions: Raw_Str,
}
@(private)
Raw_Picker :: struct {
	title, directory, file_name: Raw_Str,
	filters:                     [^]Raw_Filter,
	filters_len:                 uint,
	multiple:                    bool,
}
@(private)
Raw_Paths_Fn :: #type proc "c" (data: rawptr, user: rawptr, paths: [^]Raw_Str, count: uint, error: [^]u8, error_len: uint)

@(private)
raw_str :: proc(s: string) -> Raw_Str {return {raw_data(s), uint(len(s))}}

// Asks with `dialog`, the picker's texts made for the call.
@(private)
ask :: proc(
	p: Picker,
	dialog: proc "c" (picker: ^Raw_Picker, done: Raw_Paths_Fn, data, user: rawptr),
	done: Raw_Paths_Fn,
	f: rawptr,
	user: rawptr = nil,
) {
	filters := make([]Raw_Filter, len(p.filters), context.temp_allocator)
	for filter, i in p.filters {
		filters[i] = {raw_str(filter.name), raw_str(strings.join(filter.extensions, ",", context.temp_allocator))}
	}
	raw := Raw_Picker{raw_str(p.title), raw_str(p.directory), raw_str(p.file_name), raw_data(filters), uint(len(filters)), p.multiple}
	dialog(&raw, done, f, user)
}

@(private)
call_paths :: proc "c" (data: rawptr, _: rawptr, paths: [^]Raw_Str, count: uint, error: [^]u8, error_len: uint) {
	context = handler_context
	picked := make([]string, count, context.temp_allocator)
	for i in 0 ..< int(count) {
		picked[i] = string(paths[i].at[:paths[i].len])
	}
	(cast(proc(_: []string, _: string))data)(picked, string(error[:error_len]))
}
@(private)
call_path :: proc "c" (data: rawptr, _: rawptr, paths: [^]Raw_Str, count: uint, error: [^]u8, error_len: uint) {
	context = handler_context
	path := string(paths[0].at[:paths[0].len]) if count > 0 else ""
	(cast(proc(_: string, _: string))data)(path, string(error[:error_len]))
}
@(private)
call_paths_data :: proc "c" (data: rawptr, user: rawptr, paths: [^]Raw_Str, count: uint, error: [^]u8, error_len: uint) {
	context = handler_context
	picked := make([]string, count, context.temp_allocator)
	for i in 0 ..< int(count) {
		picked[i] = string(paths[i].at[:paths[i].len])
	}
	(cast(proc(_: []string, _: string, _: rawptr))data)(picked, string(error[:error_len]), user)
}
@(private)
call_path_data :: proc "c" (data: rawptr, user: rawptr, paths: [^]Raw_Str, count: uint, error: [^]u8, error_len: uint) {
	context = handler_context
	path := string(paths[0].at[:paths[0].len]) if count > 0 else ""
	(cast(proc(_: string, _: string, _: rawptr))data)(path, string(error[:error_len]), user)
}

// Asks the person for files to open: `done` hears the paths they picked
// (none if they cancelled), or why it couldn't ask; each lent for the call.
// With `data`, each hands it back.
open_files :: proc {open_files_plain, open_files_data}
open_files_plain :: proc(p: Picker, done: proc(paths: []string, err: string)) {
	ask(p, zgx_open_files, call_paths, rawptr(done))
}
open_files_data :: proc(p: Picker, done: proc(paths: []string, err: string, data: ^$T), data: ^T) {
	ask(p, zgx_open_files, call_paths_data, rawptr(done), data)
}
// Asks the person where to save: `done` hears the path ("" if they
// cancelled), or why it couldn't ask.
save_file :: proc {save_file_plain, save_file_data}
save_file_plain :: proc(p: Picker, done: proc(path: string, err: string)) {
	ask(p, zgx_save_file, call_path, rawptr(done))
}
save_file_data :: proc(p: Picker, done: proc(path: string, err: string, data: ^$T), data: ^T) {
	ask(p, zgx_save_file, call_path_data, rawptr(done), data)
}
// Asks the person for a folder: `done` hears its path ("" if they
// cancelled), or why it couldn't ask.
open_folder :: proc {open_folder_plain, open_folder_data}
open_folder_plain :: proc(p: Picker, done: proc(path: string, err: string)) {
	ask(p, zgx_open_folder, call_path, rawptr(done))
}
open_folder_data :: proc(p: Picker, done: proc(path: string, err: string, data: ^$T), data: ^T) {
	ask(p, zgx_open_folder, call_path_data, rawptr(done), data)
}

// How serious a prompt is: its icon.
Prompt_Level :: enum u32 {
	Info,
	Warning,
	Error,
}
// Which buttons a prompt offers.
Prompt_Buttons :: enum u32 {
	Ok,
	Ok_Cancel,
	Yes_No,
	Yes_No_Cancel,
}
// The button a prompt was answered with: `Custom` one the platform labelled
// otherwise (`text` its label); `Failed` it couldn't show (`text` why).
Prompt_Response :: enum u32 {
	Ok,
	Cancel,
	Yes,
	No,
	Custom,
	Failed,
}
// A native prompt's heading, message, level and buttons.
Prompt_Options :: struct {
	title, description: string,
	level:              Prompt_Level,
	buttons:            Prompt_Buttons,
}
// Shows a native prompt over `window` (0: the main one): `done` hears the
// button it was answered with, once, `text` lent for the call. A window
// off screen answers `.Cancel`; a headless one `.Failed`.
//
//	ui.prompt({title = "Discard changes?", buttons = .Yes_No, level = .Warning}, proc(r: ui.Prompt_Response, _: string) {
//		if r == .Yes {discard()}
//	})
prompt :: proc {prompt_plain, prompt_data}
prompt_plain :: proc(o: Prompt_Options, done: proc(answer: Prompt_Response, text: string), window: Window_Id = 0) {
	zgx_prompt(win_of(window), raw_str(o.title), raw_str(o.description), u32(o.level), u32(o.buttons), call_prompt, rawptr(done), nil)
}
// With `data`, handed back to `done`.
prompt_data :: proc(o: Prompt_Options, done: proc(answer: Prompt_Response, text: string, data: ^$T), data: ^T, window: Window_Id = 0) {
	zgx_prompt(win_of(window), raw_str(o.title), raw_str(o.description), u32(o.level), u32(o.buttons), call_prompt_data, rawptr(done), data)
}
@(private)
call_prompt :: proc "c" (data, _: rawptr, answer: u32, at: [^]u8, len: uint) {
	context = handler_context
	(cast(proc(_: Prompt_Response, _: string))data)(Prompt_Response(answer), string(at[:len]))
}
@(private)
call_prompt_data :: proc "c" (data, user: rawptr, answer: u32, at: [^]u8, len: uint) {
	context = handler_context
	(cast(proc(_: Prompt_Response, _: string, _: rawptr))data)(Prompt_Response(answer), string(at[:len]), user)
}

// HTTP requests (Luau's `ui.fetch`), over HTTP and HTTPS: each on a thread
// of its own, the window waking only as its answer arrives. `done` hears
// the answer once, on the interface's thread, what it shows lent for the
// call; a body that is JSON reads with core:encoding/json.
//
//	ui.fetch("https://api.example/people", proc(r: ui.Response, _: rawptr) {
//		if r.ok {fmt.println(r.body)}
//	})
//
// A body can be read as it arrives (a model's reply, a log): `on_chunk`
// hears its text in whole characters, `on_event` each server-sent event
// (`text/event-stream`); `done`'s body is then empty. A file (`file`) or a
// form (`multipart`) is sent as the body, read off the interface's thread.
Fetch :: distinct u64
Header :: struct {
	name, value: string,
}
Response :: struct {
	// 0 when none came: `error` says why ("cancelled" after `cancel_fetch`).
	status:  int,
	// A 2xx status.
	ok:      bool,
	// Names in lower case.
	headers: []Header,
	body:    string,
	error:   string,
}
Server_Event :: struct {
	// "message" unless named.
	event: string,
	// Its `data` lines, joined by line breaks.
	data:  string,
	id:    string,
	has_id: bool,
}
Fetch_Options :: struct {
	// "GET" when empty.
	method:      string,
	headers:     []Header,
	// Sent when not empty.
	body:        string,
	// A file sent as the body (its path), its type the file's: a POST
	// unless `method` says.
	file:        string,
	// A form's fields sent as `multipart/form-data`, in order: a POST
	// unless `method` says.
	multipart:   []Form_Part,
	on_chunk:    proc(text: string, data: rawptr),
	on_event:    proc(e: Server_Event, data: rawptr),
	// How much of the body has gone out (an upload's bar).
	on_progress: proc(sent, total: u64, data: rawptr),
	// What each handler and `done` is given.
	data:        rawptr,
}

// A field of a `multipart` form: its text, or with `file` the path of a
// file sent (its name and type the file's).
Form_Part :: struct {
	name, value: string,
	file:        bool,
}

@(private)
Raw_Request :: struct {
	url, method:  Raw_Str,
	headers:      [^]Raw_Str,
	header_count: uint,
	body:         Raw_Str,
	has_body:     bool,
	file:         Raw_Str,
	parts:        [^]Raw_Form_Part,
	part_count:   uint,
}
@(private)
Raw_Form_Part :: struct {
	name, value: Raw_Str,
	is_file:     bool,
}
@(private)
Raw_Response :: struct {
	status:       u16,
	headers:      [^]Raw_Str,
	header_count: uint,
	body, error:  Raw_Str,
}
@(private)
Raw_Server_Event :: struct {
	event, data, id: Raw_Str,
	has_id:          bool,
}
@(private)
Raw_Fetch_Calls :: struct {
	done:     proc "c" (data, user: rawptr, r: ^Raw_Response),
	chunk:    proc "c" (data, user: rawptr, text: Raw_Str),
	event:    proc "c" (data, user: rawptr, e: ^Raw_Server_Event),
	progress: proc "c" (data, user: rawptr, sent, total: u64),
	data:     rawptr,
	user:     rawptr,
}
// A request's handlers, kept until `done` is told.
@(private)
Fetching :: struct {
	done: proc(r: Response, data: rawptr),
	opts: Fetch_Options,
}

@(private)
str_of :: proc "contextless" (s: Raw_Str) -> string {return string(s.at[:s.len])}

@(private)
fetch_done :: proc "c" (data, _: rawptr, raw: ^Raw_Response) {
	context = handler_context
	f := cast(^Fetching)data
	headers := make([]Header, raw.header_count, context.temp_allocator)
	for &h, i in headers {
		h = {str_of(raw.headers[2 * i]), str_of(raw.headers[2 * i + 1])}
	}
	status := int(raw.status)
	if f.done != nil {
		f.done({status, status >= 200 && status < 300, headers, str_of(raw.body), str_of(raw.error)}, f.opts.data)
	}
	// The heap's: told on whichever context the interface's thread has.
	free(f, runtime.heap_allocator())
}
@(private)
fetch_chunk :: proc "c" (data, _: rawptr, text: Raw_Str) {
	context = handler_context
	f := cast(^Fetching)data
	f.opts.on_chunk(str_of(text), f.opts.data)
}
@(private)
fetch_event :: proc "c" (data, _: rawptr, e: ^Raw_Server_Event) {
	context = handler_context
	f := cast(^Fetching)data
	f.opts.on_event({str_of(e.event), str_of(e.data), str_of(e.id), e.has_id}, f.opts.data)
}
@(private)
fetch_progress :: proc "c" (data, _: rawptr, sent, total: u64) {
	context = handler_context
	f := cast(^Fetching)data
	f.opts.on_progress(sent, total, f.opts.data)
}

// Requests `url`: `done` hears the answer once (a cancelled request's too,
// its error "cancelled"), given `opts.data`. The options' texts are copied.
fetch :: proc(url: string, done: proc(r: Response, data: rawptr), opts := Fetch_Options{}) -> Fetch {
	f := new(Fetching, runtime.heap_allocator())
	f^ = {done, opts}
	headers := make([]Raw_Str, 2 * len(opts.headers), context.temp_allocator)
	for h, i in opts.headers {
		headers[2 * i], headers[2 * i + 1] = raw_str(h.name), raw_str(h.value)
	}
	parts := make([]Raw_Form_Part, len(opts.multipart), context.temp_allocator)
	for p, i in opts.multipart {parts[i] = {raw_str(p.name), raw_str(p.value), p.file}}
	request := Raw_Request{raw_str(url), raw_str(opts.method), raw_data(headers), uint(len(opts.headers)), raw_str(opts.body), len(opts.body) > 0, raw_str(opts.file), raw_data(parts), uint(len(parts))}
	calls := Raw_Fetch_Calls {
		done     = fetch_done,
		chunk    = fetch_chunk if opts.on_chunk != nil else nil,
		event    = fetch_event if opts.on_event != nil else nil,
		progress = fetch_progress if opts.on_progress != nil else nil,
		data     = f,
	}
	return Fetch(zgx_fetch(current_runtime, &request, &calls))
}
// Stops a request still going: its connection closes, and `done` hears
// "cancelled" (nothing else after).
cancel_fetch :: proc(f: Fetch) {zgx_fetch_cancel(u64(f))}

// What the system asks the app to open: a file opened with it, a link to
// it (its `application_id`'s scheme), a second launch's. `f` hears the
// files' paths and the other URLs, lent for the call. Several may listen (a
// router's beside the app's own); what came before the first was added
// waits for it (the launch's files). Each listens until `release_opener`.
//
//	ui.on_open(proc(files, urls: []string) {for f in files {open_document(f)}})
Opener :: distinct u64
on_open_plain :: proc(f: proc(files, urls: []string)) -> Opener {
	return Opener(zgx_on_open(call_open, rawptr(f), nil))
}
on_open_data :: proc(f: proc(files, urls: []string, data: ^$T), data: ^T) -> Opener {
	return Opener(zgx_on_open(call_open_data, rawptr(f), data))
}
on_open :: proc {
	on_open_plain,
	on_open_data,
}
// Stops a handler `on_open` added; false if it had stopped.
release_opener :: proc(o: Opener) -> bool {return zgx_on_open_release(u64(o))}
// Hands the handlers `urls` as the system does (`file://` URLs, or paths of
// files, as files): the files the app's command line names.
//
//	ui.open_urls(..os.args[1:])
open_urls :: proc(urls: ..string) {
	raw := make([]Raw_Str, len(urls), context.temp_allocator)
	for u, i in urls {raw[i] = raw_str(u)}
	zgx_open_urls(raw_data(raw), uint(len(raw)))
}
@(private)
strings_of :: proc(list: [^]Raw_Str, n: uint) -> []string {
	out := make([]string, n, context.temp_allocator)
	for i in 0 ..< int(n) {out[i] = string(list[i].at[:list[i].len])}
	return out
}
@(private)
call_open :: proc "c" (data, _: rawptr, files: [^]Raw_Str, nf: uint, urls: [^]Raw_Str, nu: uint) {
	context = handler_context
	(cast(proc(_, _: []string))data)(strings_of(files, nf), strings_of(urls, nu))
}
@(private)
call_open_data :: proc "c" (data, user: rawptr, files: [^]Raw_Str, nf: uint, urls: [^]Raw_Str, nu: uint) {
	context = handler_context
	(cast(proc(_, _: []string, _: rawptr))data)(strings_of(files, nf), strings_of(urls, nu), user)
}

// The system's display settings, as CSS's `prefers-*` media queries read
// them. Read in a computed value or an effect, followed.
//
//	if .Reduced_Motion in ui.prefers() {ui.set(pose, rest)}
Preference :: enum u32 {
	Reduced_Motion,
	More_Contrast,
	Reduced_Transparency,
}
prefers :: proc() -> bit_set[Preference;u32] {return transmute(bit_set[Preference;u32])zgx_prefers(current_runtime)}
// The modifier keys held now, one alone included (Command held to show
// shortcut hints, which no `on_key` hears): of `.Shift`, `.Ctrl`, `.Alt`,
// `.Meta`. All up as the window loses focus. Read in a computed value or
// an effect, followed.
modifiers :: proc() -> bit_set[Held;u32] {return transmute(bit_set[Held;u32])zgx_modifiers(current_runtime)}

// Folders kept past a run (Luau's `ui.open_folder { remember }`,
// `ui.remembered_folder` and `folder:forget()`): the platform's grant to a
// folder the person picked (a bookmark on macOS, which follows the folder
// moved or renamed; its path elsewhere), kept in a file of the app's own
// data, and on a later run the folder it names.
//
//	ui.open_folder({}, proc(path, err: string) {
//		if path != "" {ui.remember_folder(path, library_grant)}
//	})
//	// a later run:
//	if folder, ok := ui.remembered_folder(library_grant); ok {defer delete(folder)}
//
// A sandboxed macOS app needs the `com.apple.security.files.bookmarks.app-scope`
// entitlement to make one. Each needs the interface shown.

// Keeps `folder`'s grant in `file`; whether the platform made one and it
// was written.
remember_folder :: proc(folder, file: string) -> bool {
	grant := Read_Into{allocator = context.temp_allocator}
	if !zgx_folder_grant(raw_str(folder), read_into, &grant, nil) {return false}
	return os.write_entire_file(file, transmute([]u8)grant.text) == nil
}

@(private)
Resolved_Into :: struct {
	path:      string,
	renewed:   []u8,
	stale:     bool,
	allocator: runtime.Allocator,
}
@(private)
resolved_into :: proc "c" (data, _: rawptr, path, renewed: Raw_Str, has_renewed: bool) {
	context = handler_context
	into := cast(^Resolved_Into)data
	into.path = strings.clone(string(path.at[:path.len]), into.allocator)
	if has_renewed {
		into.renewed = transmute([]u8)strings.clone(string(renewed.at[:renewed.len]), context.temp_allocator)
		into.stale = true
	}
}

// The folder whose grant `file` keeps, made with `allocator`, if it still
// resolves (not ok: no file, the folder gone, or the grant refused); its
// access begun until `release_folder`. A stale grant (the folder moved) is
// renewed in `file`.
remembered_folder :: proc(file: string, allocator := context.allocator) -> (folder: string, ok: bool) {
	grant, err := os.read_entire_file(file, context.temp_allocator)
	if err != nil {return "", false}
	into := Resolved_Into{allocator = allocator}
	if !zgx_folder_resolve(raw_data(grant), uint(len(grant)), resolved_into, &into, nil) {return "", false}
	if into.stale {_ = os.write_entire_file(file, into.renewed)}
	return into.path, true
}
// Ends the access `remembered_folder` began to `folder`.
release_folder :: proc(folder: string) {zgx_folder_release(raw_str(folder))}
// Keeps the grant in `file` no more (Luau's `folder:forget()`): a later
// `remembered_folder(file)` is not ok. This run's access stays.
forget_folder :: proc(file: string) -> bool {return os.remove(file) == nil}

@(private)
Asking :: struct {
	download: Download,
	status:   proc(state: Download_State, received: u64, total: i64, error: string),
	done:     proc(path: string),
}
@(private)
call_ask_download :: proc "c" (data: rawptr, _: rawptr, paths: [^]Raw_Str, count: uint, error: [^]u8, error_len: uint) {
	context = handler_context
	a := cast(^Asking)data
	path := string(paths[0].at[:paths[0].len]) if count > 0 else ""
	if path != "" {save_download(a.download, path, a.status)} else {cancel_download(a.download)}
	if a.done != nil {a.done(path)}
	free(a, runtime.heap_allocator())
}
// Asks the person where to save a download (Luau's `d:ask`): the save
// dialog, suggesting its name unless `p` names another, then saves it
// there, `status` (if given) hearing how it goes; cancelled with the
// dialog. `done` hears the path ("" cancelled).
ask_download :: proc(
	d: Download,
	p := Picker{},
	status: proc(state: Download_State, received: u64, total: i64, error: string) = nil,
	done: proc(path: string) = nil,
) {
	p := p
	if p.file_name == "" {p.file_name = d.name}
	a := new(Asking, runtime.heap_allocator())
	a^ = {d, status, done}
	ask(p, zgx_save_file, call_ask_download, a)
}

// WebSockets (Luau's `ui.socket`), `ws://` and `wss://`: a connection kept
// open (a chat's, a feed's), its handlers called on the interface's thread.
// Its `status` is a state, for a banner; what is sent while it isn't open
// waits and goes in order once it is. A connection that ends or fails
// opens again after a wait growing with each attempt (`reconnect`), until
// `close_socket` or `release_socket`.
//
//	on_message :: proc(message: string, binary: bool, _: rawptr) {fmt.println(message)}
//	chat := ui.socket("wss://chat.example/room/1", {on_message = on_message})
//	defer ui.release_socket(chat)
//	ui.send(chat, "hello")
//
// Its URL may be a proc: a state it reads changing (a room, a token) opens
// it again at once, its attempts from none.
//
//	room_url :: proc(_: rawptr) -> string {return fmt.tprintf("wss://chat.example/room/%d", ui.get(room))}
//	chat := ui.socket(room_url, {on_message = on_message})
Socket :: struct {
	raw:      rawptr,
	// 0 connecting, 1 open, 2 reconnecting, 3 closed (`Socket_Status`).
	status:   Int,
	// Attempts since it was last open.
	attempt:  Int,
	// The wait before it opens again, in ms.
	retry_in: Num,
	// The bytes sent and not yet taken by the connection.
	buffered: Num,
}
Socket_Status :: enum i64 {
	Connecting,
	Open,
	Reconnecting,
	Closed,
}
// The wait before it opens again: `min` ms after the first failure,
// `factor` times longer each attempt after, at most `max`, give or take
// `jitter` of it, for at most `attempts`. All zero: Luau's default (500,
// 30,000, 2, 0.2, no limit).
Reconnect :: struct {
	min, max, factor, jitter, attempts: f64,
}
Socket_Options :: struct {
	// The subprotocols it asks for, in order.
	protocols:    []string,
	reconnect:    Reconnect,
	// It doesn't open again once it ends.
	no_reconnect: bool,
	// The bytes it queues at most (0: 16 MB): past them `send` refuses.
	max_buffered: f64,
	on_open:      proc(data: rawptr),
	// A message, lent for the call: text, or a binary message's bytes.
	on_message:   proc(message: string, binary: bool, data: rawptr),
	// It ended: `error` why if it failed, else "".
	on_close:     proc(error: string, data: rawptr),
	// What each handler is given.
	data:         rawptr,
}

@(private)
Raw_Socket_Options :: struct {
	url:                                              Raw_Str,
	protocols:                                        [^]Raw_Str,
	protocol_count:                                   uint,
	reconnect:                                        bool,
	min, max, factor, jitter, attempts, max_buffered: f64,
	url_of:                                           proc "c" (data, user: rawptr, out: ^Raw_Str),
}
// A socket's handlers and, if followed, its URL's proc.
@(private)
Held_Socket :: struct {
	using opts: Socket_Options,
	url:        proc(data: rawptr) -> string,
}
@(private)
socket_heard :: proc "c" (data, _: rawptr, kind: u32, at: [^]u8, len: uint) {
	context = handler_context
	o := cast(^Held_Socket)data
	text := string(at[:len])
	switch kind {
	case 0:
		if o.on_open != nil {o.on_open(o.data)}
	case 1, 2:
		if o.on_message != nil {o.on_message(text, kind == 2, o.data)}
	case 3:
		if o.on_close != nil {o.on_close(text, o.data)}
	}
}
@(private)
socket_free :: proc "c" (data, _: rawptr) {
	context = handler_context
	free(cast(^Held_Socket)data, runtime.heap_allocator())
}
@(private)
socket_url :: proc "c" (data, _: rawptr, out: ^Raw_Str) {
	context = handler_context
	s := cast(^Held_Socket)data
	out^ = raw_str(s.url(s.data))
}

// Opens a WebSocket to `url`: a string, or a proc given `opts.data`
// returning one (`socket_followed`).
socket :: proc {
	socket_to,
	socket_followed,
}
socket_to :: proc(url: string, opts := Socket_Options{}) -> Socket {return open_socket(url, nil, opts)}
// Opens a WebSocket to what `url` returns, followed: a state it reads
// changing opens it again at once, its attempts from none. The string it
// returns need only live until it returns (`fmt.tprintf`'s).
socket_followed :: proc(url: proc(data: rawptr) -> string, opts := Socket_Options{}) -> Socket {return open_socket("", url, opts)}
@(private)
open_socket :: proc(url: string, url_of: proc(data: rawptr) -> string, opts: Socket_Options) -> Socket {
	protocols := make([]Raw_Str, len(opts.protocols), context.temp_allocator)
	for p, i in opts.protocols {protocols[i] = raw_str(p)}
	r := opts.reconnect
	if r == {} {r = {500, 30_000, 2, 0.2, max(f64)}}
	raw := Raw_Socket_Options{raw_str(url), raw_data(protocols), uint(len(protocols)), !opts.no_reconnect, r.min, r.max, r.factor, r.jitter, r.attempts, opts.max_buffered, nil}
	if url_of != nil {raw.url_of = socket_url}
	held := new(Held_Socket, runtime.heap_allocator())
	held^ = {opts, url_of}
	held.protocols = nil
	s := zgx_socket_open(current_runtime, &raw, socket_heard, held, nil, socket_free)
	return {s, Int(zgx_socket_state(s, 0)), Int(zgx_socket_state(s, 1)), Num(zgx_socket_state(s, 2)), Num(zgx_socket_state(s, 3))}
}
// Sends text (or with `binary`, a binary message) once it is open: false
// past `max_buffered`, or once it is closed for good.
send :: proc(s: Socket, message: string, binary := false) -> bool {
	return zgx_socket_send(s.raw, raw_data(message), uint(len(message)), binary)
}
// Closes it until `reconnect_socket`.
close_socket :: proc(s: Socket) {zgx_socket_close(s.raw)}
// Opens it again now: after `close_socket`, or cutting a wait short.
reconnect_socket :: proc(s: Socket) {zgx_socket_reconnect(s.raw)}
// Why it last ended, if it failed, made with `allocator`; followed where
// read in a computed value or an effect.
socket_error :: proc(s: Socket, allocator := context.allocator) -> (error: string, failed: bool) {
	into := Read_Into{allocator = allocator}
	failed = zgx_socket_error(s.raw, read_into, &into, nil)
	return into.text, failed
}
// Closes it and lets go of it (not from its own handlers).
release_socket :: proc(s: Socket) {zgx_socket_release(s.raw)}
