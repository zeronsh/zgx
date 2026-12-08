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

import "base:runtime"
import "core:os"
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
// Puts `text` on the clipboard; whether it took it.
clipboard_write :: proc(text: string) -> bool {return zgx_clipboard_write(raw_data(text), uint(len(text)))}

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
// Shows a system notification: `title` in bold, `body` under it; one with
// the same `tag` replaces it. `done` (if any) hears how it went once the
// system has it, and why not (the text lent for the call).
notify :: proc(title: string, body := "", tag := "", done: proc(outcome: Notified, why: string) = nil) {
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
) {
	filters := make([]Raw_Filter, len(p.filters), context.temp_allocator)
	for filter, i in p.filters {
		filters[i] = {raw_str(filter.name), raw_str(strings.join(filter.extensions, ",", context.temp_allocator))}
	}
	raw := Raw_Picker{raw_str(p.title), raw_str(p.directory), raw_str(p.file_name), raw_data(filters), uint(len(filters)), p.multiple}
	dialog(&raw, done, f, nil)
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

// Asks the person for files to open: `done` hears the paths they picked
// (none if they cancelled), or why it couldn't ask; each lent for the call.
open_files :: proc(p: Picker, done: proc(paths: []string, err: string)) {
	ask(p, zgx_open_files, call_paths, rawptr(done))
}
// Asks the person where to save: `done` hears the path ("" if they
// cancelled), or why it couldn't ask.
save_file :: proc(p: Picker, done: proc(path: string, err: string)) {
	ask(p, zgx_save_file, call_path, rawptr(done))
}
// Asks the person for a folder: `done` hears its path ("" if they
// cancelled), or why it couldn't ask.
open_folder :: proc(p: Picker, done: proc(path: string, err: string)) {
	ask(p, zgx_open_folder, call_path, rawptr(done))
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
// (`text/event-stream`); `done`'s body is then empty. A file is sent by
// reading it (core:os) as the body.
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
	on_chunk:    proc(text: string, data: rawptr),
	on_event:    proc(e: Server_Event, data: rawptr),
	// How much of the body has gone out (an upload's bar).
	on_progress: proc(sent, total: u64, data: rawptr),
	// What each handler and `done` is given.
	data:        rawptr,
}

@(private)
Raw_Request :: struct {
	url, method:  Raw_Str,
	headers:      [^]Raw_Str,
	header_count: uint,
	body:         Raw_Str,
	has_body:     bool,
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
	request := Raw_Request{raw_str(url), raw_str(opts.method), raw_data(headers), uint(len(opts.headers)), raw_str(opts.body), len(opts.body) > 0}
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
//		if path != "" {ui.keep_folder(path, library_grant)}
//	})
//	// a later run:
//	if folder, ok := ui.kept_folder(library_grant); ok {defer delete(folder)}
//
// A sandboxed macOS app needs the `com.apple.security.files.bookmarks.app-scope`
// entitlement to make one. Each needs the interface shown.

// Keeps `folder`'s grant in `file`; whether the platform made one and it
// was written.
keep_folder :: proc(folder, file: string) -> bool {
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
kept_folder :: proc(file: string, allocator := context.allocator) -> (folder: string, ok: bool) {
	grant, err := os.read_entire_file(file, context.temp_allocator)
	if err != nil {return "", false}
	into := Resolved_Into{allocator = allocator}
	if !zgx_folder_resolve(raw_data(grant), uint(len(grant)), resolved_into, &into, nil) {return "", false}
	if into.stale {_ = os.write_entire_file(file, into.renewed)}
	return into.path, true
}
// Ends the access `kept_folder` began to `folder`.
release_folder :: proc(folder: string) {zgx_folder_release(raw_str(folder))}
// Keeps the grant in `file` no more (Luau's `folder:forget()`): a later
// `kept_folder(file)` is not ok. This run's access stays.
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
	free(a)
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
	a := new(Asking)
	a^ = {d, status, done}
	ask(p, zgx_save_file, call_ask_download, a)
}
