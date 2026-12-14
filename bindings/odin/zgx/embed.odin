// What zgx embeds: web views, terminals, 3D scenes, video and audio.
//
// This area's numbers are `generated_embed.odin`'s, its C functions
// `crates/zgx-c/src/embed.rs`'s (declared in foreign.odin, whose
// `foreign import` is its file's alone), its
// views `zgx_script::native::areas::embed`'s; what it still lacks of Luau's
// API is `bindings/odin/parity/embed.txt`'s.
//
//	shell := ui.term({cwd = "~"})
//	ui.terminal(shell, {ui.grow(1)})
//	ui.text({ui.term_title(shell)})
package zgx

import "base:runtime"
import "core:strconv"
import "core:strings"

// Terminals.

// A terminal session: its shell (or command), shown by `terminal`, live
// until `release_term`.
Term :: distinct rawptr

// How a session starts: its command line (empty: the login shell), where
// (empty: home; `~` is home), what it adds to the environment, its font
// size (0: the configured one).
Term_Options :: struct {
	command, cwd: string,
	// Names and values: `{{"TERM_PROGRAM", "mine"}}`.
	env:          [][2]string,
	font_size:    f32,
}
@(private)
Raw_Term_Options :: struct {
	command, cwd: Raw_Str,
	env:          [^]Raw_Str,
	env_len:      uint,
	font_size:    f32,
}
// A session, started as `o` says once a `terminal` first shows it.
term :: proc(o: Term_Options = {}) -> Term {
	env := make([]Raw_Str, 2 * len(o.env), context.temp_allocator)
	for pair, i in o.env {
		env[2 * i], env[2 * i + 1] = raw_str(pair[0]), raw_str(pair[1])
	}
	raw := Raw_Term_Options{raw_str(o.command), raw_str(o.cwd), raw_data(env), uint(len(o.env)), o.font_size}
	return Term(zgx_term_new(current_runtime, &raw))
}
// Lets it go: its process ends and what showed it shows nothing.
release_term :: proc(t: Term) {zgx_term_release(rawptr(t))}
// Shows `t`: the platform's terminal (Ghostty on macOS) drawing it.
terminal :: proc(t: Term, args: []Arg = nil) -> Node {
	own := [1]Raw_Prop{{prop = EXTRA_TERM, tag = TAG_INDEX, a = u64(uintptr(zgx_term_terminal(rawptr(t))))}}
	return node(KIND_TERMINAL, args, own[:])
}

// Its state, each read followed alone (in a computed or an effect).
@(private)
term_text :: proc(t: Term, which: u32, allocator: runtime.Allocator) -> string {
	into := Read_Into{allocator = allocator}
	zgx_term_text(rawptr(t), which, read_into, &into, nil)
	return into.text
}
// The title its program set; empty until one does.
term_title :: proc(t: Term, allocator := context.temp_allocator) -> string {return term_text(t, 0, allocator)}
// The working directory its shell reported.
term_pwd :: proc(t: Term, allocator := context.temp_allocator) -> string {return term_text(t, 1, allocator)}
// Its foreground process's name ("zsh", "nvim").
term_process :: proc(t: Term, allocator := context.temp_allocator) -> string {return term_text(t, 2, allocator)}
// Its foreground process's id (0: unknown).
term_pid :: proc(t: Term) -> int {return int(zgx_term_num(rawptr(t), 0))}
term_columns :: proc(t: Term) -> int {return int(zgx_term_num(rawptr(t), 1))}
term_rows :: proc(t: Term) -> int {return int(zgx_term_num(rawptr(t), 2))}
// A program's progress report (OSC 9;4): 0 to 1, negative while
// indeterminate; not ok without one.
term_progress :: proc(t: Term) -> (progress: f64, ok: bool) {
	p := zgx_term_num(rawptr(t), 3)
	return p, p == p
}
// Its process's exit code, once it has ended.
term_exited :: proc(t: Term) -> (code: int, ok: bool) {
	c := zgx_term_num(rawptr(t), 4)
	return int(c) if c == c else 0, c == c
}
term_focused :: proc(t: Term) -> bool {return zgx_term_num(rawptr(t), 5) != 0}
// The bell rang since it last had focus.
term_bell :: proc(t: Term) -> bool {return zgx_term_num(rawptr(t), 6) != 0}
term_progress_error :: proc(t: Term) -> bool {return zgx_term_num(rawptr(t), 7) != 0}
// Where the pointer is over it, in points from its top left.
term_pointer :: proc(t: Term) -> (at: [2]f32, ok: bool) {
	ok = zgx_term_pointer(rawptr(t), &at)
	return
}
// Its id, unique among sessions.
term_id :: proc(t: Term) -> u64 {return zgx_term_id(rawptr(t))}

// What the running program says of itself (OSC 7501).
Program_State :: enum u32 {
	Idle,
	Working,
	Done,
	Blocked,
	Error,
}
Program_Status :: struct {
	state:          Program_State,
	// 0 to 100 while working or blocked; -1 indeterminate.
	progress:       int,
	child_blocked:  bool,
	// When it last changed state, in Unix milliseconds.
	since_ms:       u64,
	// What a blocked program waits for ("permission"), its id, label and
	// detail.
	kind, app:      string,
	title, msg:     string,
}
@(private)
Raw_Program_Status :: struct {
	state:              u32,
	progress:           i32,
	child_blocked:      bool,
	since_ms:           u64,
	kind, app, title, msg: Raw_Str,
}
@(private)
Status_Into :: struct {
	status:    Program_Status,
	allocator: runtime.Allocator,
}
@(private)
call_status :: proc "c" (data, _: rawptr, s: ^Raw_Program_Status) {
	context = handler_context
	into := (^Status_Into)(data)
	text :: proc(s: Raw_Str, a: runtime.Allocator) -> string {return strings.clone(string(s.at[:s.len]), a)}
	into.status = {
		state         = Program_State(s.state),
		progress      = int(s.progress),
		child_blocked = s.child_blocked,
		since_ms      = s.since_ms,
		kind          = text(s.kind, into.allocator),
		app           = text(s.app, into.allocator),
		title         = text(s.title, into.allocator),
		msg           = text(s.msg, into.allocator),
	}
}
// Not ok until the program says.
term_status :: proc(t: Term, allocator := context.temp_allocator) -> (status: Program_Status, ok: bool) {
	into := Status_Into{allocator = allocator}
	ok = zgx_term_status(rawptr(t), call_status, &into, nil)
	return into.status, ok
}

focus_term :: proc(t: Term) {zgx_term_do(rawptr(t), 0)}
blur_term :: proc(t: Term) {zgx_term_do(rawptr(t), 1)}
// Ends its process; the session stays until released.
close_term :: proc(t: Term) {zgx_term_do(rawptr(t), 2)}
// Types `text` into it.
term_input :: proc(t: Term, text: string) {zgx_term_send(rawptr(t), 0, raw_data(text), uint(len(text)))}
// Pastes `text` (bracketed, where its program asks).
term_paste :: proc(t: Term, text: string) {zgx_term_send(rawptr(t), 1, raw_data(text), uint(len(text)))}
// A Ghostty binding action: "clear_screen", "copy_to_clipboard".
term_binding :: proc(t: Term, action: string) {zgx_term_send(rawptr(t), 2, raw_data(action), uint(len(action)))}
// Whether closing it would end something besides an idle shell.
term_needs_confirm :: proc(t: Term) -> bool {return zgx_term_needs_confirm(rawptr(t))}

// A picture of what it shows now, at most `max_width` pixels wide: its
// RGBA pixels (made with `allocator`). Not ok before it shows, or where the
// platform takes none.
Pixels :: struct {
	width, height: int,
	rgba:          []u8,
}
@(private)
Pixels_Into :: struct {
	pixels:    Pixels,
	allocator: runtime.Allocator,
}
@(private)
call_pixels :: proc "c" (data, _: rawptr, width, height: u32, rgba: [^]u8, n: uint) {
	context = handler_context
	into := (^Pixels_Into)(data)
	out := make([]u8, n, into.allocator)
	copy(out, rgba[:n])
	into.pixels = {int(width), int(height), out}
}
term_snapshot :: proc(t: Term, max_width := 480, allocator := context.allocator) -> (p: Pixels, ok: bool) {
	into := Pixels_Into{allocator = allocator}
	ok = zgx_term_snapshot(rawptr(t), u32(max_width), call_pixels, &into, nil)
	return into.pixels, ok
}

// Its events: what each says.
Term_Event_Kind :: enum u32 {
	Title,
	Pwd,
	Process,
	Bell,
	Command_Finished,
	Notification,
	Close_Requested,
	Exited,
}
// `text` the title, directory or process (a notification's title), `body`
// a notification's; `code` a process's id, a command's exit code (if
// `has_code`) or the exit code; `alive` whether a close would end
// something besides an idle shell; `duration_ms` how long a command ran.
Term_Event :: struct {
	kind:        Term_Event_Kind,
	text, body:  string,
	code:        int,
	has_code:    bool,
	alive:       bool,
	duration_ms: f64,
}
@(private)
Raw_Term_Event :: struct {
	kind:        u32,
	text, body:  Raw_Str,
	code:        i64,
	has_code:    bool,
	alive:       bool,
	duration_ms: f64,
}
@(private)
term_event_of :: proc "contextless" (e: ^Raw_Term_Event) -> Term_Event {
	return {
		kind        = Term_Event_Kind(e.kind),
		text        = string(e.text.at[:e.text.len]),
		body        = string(e.body.at[:e.body.len]),
		code        = int(e.code),
		has_code    = e.has_code,
		alive       = e.alive,
		duration_ms = e.duration_ms,
	}
}
@(private)
call_term_event :: proc "c" (data, _: rawptr, e: ^Raw_Term_Event) {
	context = handler_context
	(cast(proc(e: Term_Event))data)(term_event_of(e))
}
@(private)
call_term_event_data :: proc "c" (data, user: rawptr, e: ^Raw_Term_Event) {
	context = handler_context
	(cast(proc(e: Term_Event, data: rawptr))data)(term_event_of(e), user)
}
// Its events to `handler` (texts lent for the call), in place of the last;
// nil: none. With `data`, handed back with each: which terminal, and the
// app's state for it.
on_term_event :: proc {on_term_event_plain, on_term_event_data}
on_term_event_plain :: proc(t: Term, handler: proc(e: Term_Event)) {
	zgx_term_on_event(rawptr(t), call_term_event if handler != nil else nil, rawptr(handler), nil, nil)
}
on_term_event_data :: proc(t: Term, handler: proc(e: Term_Event, data: ^$T), data: ^T) {
	zgx_term_on_event(rawptr(t), call_term_event_data if handler != nil else nil, rawptr(handler), data, nil)
}
// Tells its handler `e` as its terminal would: for tests, where a session
// has no terminal to tell it.
term_tell :: proc(t: Term, e: Term_Event) {
	raw := Raw_Term_Event{u32(e.kind), raw_str(e.text), raw_str(e.body), i64(e.code), e.has_code, e.alive, e.duration_ms}
	zgx_term_tell(rawptr(t), &raw)
}
// A program's request to read the clipboard (OSC 52): answer it once,
// `allow_clipboard_read` giving it the clipboard's text.
Clipboard_Request :: distinct rawptr
@(private)
call_clipboard_read :: proc "c" (data, _: rawptr, request: rawptr) {
	context = handler_context
	(cast(proc(r: Clipboard_Request))data)(Clipboard_Request(request))
}
@(private)
call_clipboard_read_data :: proc "c" (data, user: rawptr, request: rawptr) {
	context = handler_context
	(cast(proc(r: Clipboard_Request, data: rawptr))data)(Clipboard_Request(request), user)
}
// Programs reading the clipboard ask `handler` (with `data`, handed back
// with each); nil: the platform's terminal answers.
on_term_clipboard_read :: proc {on_term_clipboard_read_plain, on_term_clipboard_read_data}
on_term_clipboard_read_plain :: proc(t: Term, handler: proc(r: Clipboard_Request)) {
	zgx_term_on_clipboard_read(rawptr(t), call_clipboard_read if handler != nil else nil, rawptr(handler), nil, nil)
}
on_term_clipboard_read_data :: proc(t: Term, handler: proc(r: Clipboard_Request, data: ^$T), data: ^T) {
	zgx_term_on_clipboard_read(rawptr(t), call_clipboard_read_data if handler != nil else nil, rawptr(handler), data, nil)
}
answer_clipboard_read :: proc(r: Clipboard_Request, allow: bool) {zgx_term_clipboard_answer(rawptr(r), allow)}

// Web views.

// A page: its engine's view of the web, shown by `webview`, live until
// `release_web`.
Web :: distinct rawptr

// How a page is made. `profile` "" (the app's store), "ephemeral", or a
// store's name; `user_agent` "" for the platform's; each Maybe nil for its
// default: inspectable in debug builds, pages' messages and new windows
// told, painted on the GPU (Linux).
Web_Options :: struct {
	profile, user_agent: string,
	transparent:         bool,
	// Keep each page's icon (`web_favicon`), as a browser's tab shows it.
	favicons:            bool,
	inspectable:         Maybe(bool),
	messages:            Maybe(bool),
	new_windows:         Maybe(bool),
	accelerated:         Maybe(bool),
	// Ladybird where the desktop host has it, not the platform's engine.
	ladybird:            bool,
	// Scripts run in each page before its own.
	scripts:             []User_Script,
	// Schemes the app serves (`myapp://…`).
	schemes:             []Scheme,
}
// A script run in each page before the page's own: in every frame, or the
// top one alone with `main_frame_only`.
User_Script :: struct {
	source:          string,
	main_frame_only: bool,
}
// A request for a URL in a scheme the app serves, lent for the call:
// `headers` one `Name: value` a line. Any page in the view can make one (an
// `<img>`, a `fetch`): one that does more than read checks who asked
// (`main_document_url`).
Scheme_Request :: struct {
	web_view:                       u64,
	url, main_document_url, method: string,
	headers:                        string,
	body:                           []u8,
}
// What answers one request: `scheme_respond` or `scheme_fail`, once, now
// or later from any thread.
Scheme_Answer :: distinct rawptr
// A scheme (`myapp`, without `:`) and what serves its requests, on the
// interface's thread.
Scheme :: struct {
	scheme: string,
	serve:  proc(request: Scheme_Request, answer: Scheme_Answer),
}
@(private)
Raw_User_Script :: struct {
	source:          Raw_Str,
	main_frame_only: bool,
}
@(private)
Raw_Scheme_Request :: struct {
	web_view:                                u64,
	url, main_document_url, method, headers: Raw_Str,
	body:                                    [^]u8,
	body_len:                                uint,
}
@(private)
Raw_Scheme :: struct {
	scheme:     Raw_Str,
	f:          proc "c" (data, user: rawptr, request: ^Raw_Scheme_Request, answer: rawptr),
	data, user: rawptr,
	free:       proc "c" (data, user: rawptr),
}
@(private)
call_scheme :: proc "c" (data, _: rawptr, r: ^Raw_Scheme_Request, answer: rawptr) {
	context = handler_context
	text :: proc(s: Raw_Str) -> string {return string(s.at[:s.len])}
	request := Scheme_Request{r.web_view, text(r.url), text(r.main_document_url), text(r.method), text(r.headers), r.body[:r.body_len] if r.body != nil else nil}
	(cast(proc(request: Scheme_Request, answer: Scheme_Answer))data)(request, Scheme_Answer(answer))
}
// Answers a scheme's request: `status` (200 for OK), `body`, `headers` one
// `Name: value` a line (`Content-Type: text/html`).
scheme_respond :: proc(answer: Scheme_Answer, status: u16, body: []u8, headers := "") {
	zgx_scheme_respond(rawptr(answer), status, raw_str(headers), raw_data(body), uint(len(body)))
}
// Fails a scheme's request, as a network error does.
scheme_fail :: proc(answer: Scheme_Answer) {zgx_scheme_fail(rawptr(answer))}
@(private)
Raw_Web_Options :: struct {
	profile, user_agent:                             Raw_Str,
	transparent, favicons:                           bool,
	inspectable, messages, new_windows, accelerated: u8,
	engine:                                          u32,
	scripts:                                         [^]Raw_User_Script,
	script_count:                                    uint,
	schemes:                                         [^]Raw_Scheme,
	scheme_count:                                    uint,
}
@(private)
tri :: proc(b: Maybe(bool)) -> u8 {
	v, ok := b.?
	return 0 if !ok else (2 if v else 1)
}
// A page, made as `o` says.
web :: proc(o: Web_Options = {}) -> Web {
	raw := Raw_Web_Options {
		raw_str(o.profile),
		raw_str(o.user_agent),
		o.transparent,
		o.favicons,
		tri(o.inspectable),
		tri(o.messages),
		tri(o.new_windows),
		tri(o.accelerated),
		1 if o.ladybird else 0,
		nil,
		0,
		nil,
		0,
	}
	scripts := make([]Raw_User_Script, len(o.scripts), context.temp_allocator)
	for script, i in o.scripts {scripts[i] = {raw_str(script.source), script.main_frame_only}}
	schemes := make([]Raw_Scheme, len(o.schemes), context.temp_allocator)
	for scheme, i in o.schemes {schemes[i] = {raw_str(scheme.scheme), call_scheme, rawptr(scheme.serve), nil, nil}}
	raw.scripts, raw.script_count = raw_data(scripts), uint(len(scripts))
	raw.schemes, raw.scheme_count = raw_data(schemes), uint(len(schemes))
	return Web(zgx_web_new(current_runtime, &raw))
}
// Lets it go: it closes, and what showed it shows nothing.
release_web :: proc(w: Web) {zgx_web_release(rawptr(w))}

// What a `webview` shows: `web`, at `src` (followed while it changes) or
// showing `html` (relative URLs against `base_url`); neither: as it is.
Web_View :: struct {
	web:      Web,
	src:      Str,
	html:     string,
	base_url: string,
}
webview :: proc(v: Web_View, args: []Arg = nil) -> Node {
	own: [2]Raw_Prop
	own[0] = {prop = EXTRA_WEB, tag = TAG_INDEX, a = u64(uintptr(zgx_web_view(rawptr(v.web))))}
	n := 1
	if v.src != nil {
		own[n] = state_prop(EXTRA_WEB_SRC, TAG_STATE_STR, rawptr(v.src));n += 1
	} else if v.html != "" {
		zgx_web_send(rawptr(v.web), 1, raw_str(v.html), raw_str(v.base_url))
	}
	return node(KIND_WEB_VIEW, args, own[:n])
}

// Its state, each read followed alone.
@(private)
web_text :: proc(w: Web, which: u32, allocator: runtime.Allocator) -> (string, bool) {
	into := Read_Into{allocator = allocator}
	ok := zgx_web_text(rawptr(w), which, read_into, &into, nil)
	return into.text, ok
}
web_url :: proc(w: Web, allocator := context.temp_allocator) -> string {s, _ := web_text(w, 0, allocator);return s}
web_title :: proc(w: Web, allocator := context.temp_allocator) -> string {s, _ := web_text(w, 1, allocator);return s}
// The last navigation's failure, until the next starts.
web_error :: proc(w: Web, allocator := context.temp_allocator) -> (string, bool) {return web_text(w, 2, allocator)}
// The link under the pointer, as a status bar shows it (not on macOS).
web_hovered_link :: proc(w: Web, allocator := context.temp_allocator) -> (string, bool) {return web_text(w, 3, allocator)}
// The page's `theme-color`, "#rrggbbaa" (not on Windows).
web_theme_color :: proc(w: Web, allocator := context.temp_allocator) -> (string, bool) {return web_text(w, 4, allocator)}
// Why its process last ended: "crashed", "out_of_memory", "killed",
// "unknown"; not ok while it hasn't.
web_termination :: proc(w: Web, allocator := context.temp_allocator) -> (string, bool) {return web_text(w, 5, allocator)}
web_loading :: proc(w: Web) -> bool {return zgx_web_num(rawptr(w), 0) != 0}
// Its load's estimated progress, 0 to 1.
web_progress :: proc(w: Web) -> f64 {return zgx_web_num(rawptr(w), 1)}
web_can_go_back :: proc(w: Web) -> bool {return zgx_web_num(rawptr(w), 2) != 0}
web_can_go_forward :: proc(w: Web) -> bool {return zgx_web_num(rawptr(w), 3) != 0}
web_focused :: proc(w: Web) -> bool {return zgx_web_num(rawptr(w), 4) != 0}
// An element of the page is full screen (its `requestFullscreen`).
web_full_screen :: proc(w: Web) -> bool {return zgx_web_num(rawptr(w), 5) != 0}
// Its process stopped answering (not on macOS).
web_unresponsive :: proc(w: Web) -> bool {return zgx_web_num(rawptr(w), 6) != 0}
web_pointer :: proc(w: Web) -> (at: [2]f32, ok: bool) {
	ok = zgx_web_pointer(rawptr(w), &at)
	return
}
// Its icon, with `favicons` (not on macOS).
web_favicon :: proc(w: Web, allocator := context.allocator) -> (p: Pixels, ok: bool) {
	into := Pixels_Into{allocator = allocator}
	ok = zgx_web_favicon(rawptr(w), call_pixels, &into, nil)
	return into.pixels, ok
}
web_id :: proc(w: Web) -> u64 {return zgx_web_id(rawptr(w))}

web_load :: proc(w: Web, url: string) {zgx_web_send(rawptr(w), 0, raw_str(url), {})}
web_html :: proc(w: Web, html: string, base_url := "") {zgx_web_send(rawptr(w), 1, raw_str(html), raw_str(base_url))}
// Runs `js` in the page, its value unheard (`web_eval` hears it).
web_run :: proc(w: Web, js: string) {zgx_web_send(rawptr(w), 2, raw_str(js), {})}
web_zoom :: proc(w: Web, zoom: f64) {zgx_web_zoom(rawptr(w), zoom)}
web_back :: proc(w: Web) {zgx_web_do(rawptr(w), 0)}
web_forward :: proc(w: Web) {zgx_web_do(rawptr(w), 1)}
web_reload :: proc(w: Web) {zgx_web_do(rawptr(w), 2)}
web_stop :: proc(w: Web) {zgx_web_do(rawptr(w), 3)}
focus_web :: proc(w: Web) {zgx_web_do(rawptr(w), 4)}
blur_web :: proc(w: Web) {zgx_web_do(rawptr(w), 5)}
// Opens its inspector (with `inspectable`).
web_devtools :: proc(w: Web) {zgx_web_do(rawptr(w), 6)}
// Ends the page's full screen, as Escape does in a browser.
web_exit_full_screen :: proc(w: Web) {zgx_web_do(rawptr(w), 7)}
// Closes the page: it shows nothing until released.
close_web :: proc(w: Web) {zgx_web_do(rawptr(w), 8)}
// Reloads, fetching everything again; false where its engine can't.
web_reload_ignoring_cache :: proc(w: Web) -> bool {return zgx_web_do(rawptr(w), 9)}
Edit_Command :: enum u32 {
	Copy = 10,
	Cut,
	Paste,
	Select_All,
	Undo,
	Redo,
}
// An editing command, as a browser's Edit menu; false where its engine
// can't.
web_edit :: proc(w: Web, command: Edit_Command) -> bool {return zgx_web_do(rawptr(w), u32(command))}
// Prints the page: the platform's print dialog for it, as its own
// `window.print()` shows. A page not showing yet prints nothing.
web_print :: proc(w: Web) {zgx_web_do(rawptr(w), 16)}
// Ends a find: the match goes unselected, the highlights go.
web_clear_find :: proc(w: Web) {zgx_web_do(rawptr(w), 17)}
@(private)
matches_of :: proc(text: Raw_Str) -> int {
	n, counted := strconv.parse_int(string(text.at[:text.len]))
	return n if counted else -1
}
@(private)
call_find :: proc "c" (data, _: rawptr, ok: bool, text: Raw_Str) {
	context = handler_context
	(cast(proc(found: bool, matches: int))data)(ok, matches_of(text))
}
@(private)
call_find_data :: proc "c" (data, user: rawptr, ok: bool, text: Raw_Str) {
	context = handler_context
	(cast(proc(found: bool, matches: int, data: rawptr))data)(ok, matches_of(text), user)
}
// Finds `text` in the page as a browser's find bar does: the next match
// (the previous with `backwards`) selected and in view, wrapping; asking
// again steps on. `reply` hears whether there is one and how many (-1
// where the platform doesn't count), later; with `data`, handed it back.
web_find :: proc {web_find_plain, web_find_data}
web_find_plain :: proc(w: Web, text: string, reply: proc(found: bool, matches: int), backwards := false, case_sensitive := false) {
	zgx_web_find(rawptr(w), raw_str(text), backwards, case_sensitive, call_find, rawptr(reply), nil, nil)
}
web_find_data :: proc(w: Web, text: string, reply: proc(found: bool, matches: int, data: ^$T), data: ^T, backwards := false, case_sensitive := false) {
	zgx_web_find(rawptr(w), raw_str(text), backwards, case_sensitive, call_find_data, rawptr(reply), data, nil)
}
// Goes `n` pages through its history (-1 back, 1 forward).
web_go_to_history :: proc(w: Web, n: int) {zgx_web_go_to_history(rawptr(w), i32(n))}
// A page of its history.
History_Item :: struct {
	url, title: string,
}
@(private)
History_Into :: struct {
	items:     [dynamic]History_Item,
	allocator: runtime.Allocator,
}
@(private)
call_history :: proc "c" (data, _: rawptr, url, title: Raw_Str) {
	context = handler_context
	into := cast(^History_Into)data
	append(&into.items, History_Item{strings.clone(string(url.at[:url.len]), into.allocator), strings.clone(string(title.at[:title.len]), into.allocator)})
}
// The pages back from this one (forward ones with `forward`), nearest
// first (followed in an effect).
web_history :: proc(w: Web, forward := false, allocator := context.temp_allocator) -> []History_Item {
	into := History_Into{make([dynamic]History_Item, allocator), allocator}
	zgx_web_history(rawptr(w), forward, call_history, &into, nil)
	return into.items[:]
}
// What started a navigation.
Navigation_Kind :: enum u32 {
	Link,
	Form,
	Back_Forward,
	Reload,
	Form_Again,
	Other,
}
// A navigation about to start, lent for the call.
Navigation :: struct {
	url:        string,
	main_frame: bool,
	kind:       Navigation_Kind,
	// The page of the frame that started it ("" for the app's own).
	source:     string,
}
@(private)
call_navigation :: proc "c" (data, _: rawptr, url: Raw_Str, main_frame: bool, kind: u32, source: Raw_Str) -> bool {
	context = handler_context
	return (cast(proc(n: Navigation) -> bool)data)({string(url.at[:url.len]), main_frame, Navigation_Kind(kind), string(source.at[:source.len])})
}
@(private)
call_navigation_data :: proc "c" (data, user: rawptr, url: Raw_Str, main_frame: bool, kind: u32, source: Raw_Str) -> bool {
	context = handler_context
	n := Navigation{string(url.at[:url.len]), main_frame, Navigation_Kind(kind), string(source.at[:source.len])}
	return (cast(proc(n: Navigation, data: rawptr) -> bool)data)(n, user)
}
// Decides each navigation before it starts: `allow` answers at once, false
// cancels it; with `data`, handed it back. Nil lets every one go.
web_navigation_policy :: proc {web_navigation_policy_plain, web_navigation_policy_data}
web_navigation_policy_plain :: proc(w: Web, allow: proc(n: Navigation) -> bool) {
	zgx_web_navigation_policy(rawptr(w), call_navigation if allow != nil else nil, rawptr(allow), nil, nil)
}
web_navigation_policy_data :: proc(w: Web, allow: proc(n: Navigation, data: ^$T) -> bool, data: ^T) {
	zgx_web_navigation_policy(rawptr(w), call_navigation_data if allow != nil else nil, rawptr(allow), data, nil)
}

@(private)
call_reply :: proc "c" (data, _: rawptr, ok: bool, text: Raw_Str) {
	context = handler_context
	(cast(proc(ok: bool, text: string))data)(ok, string(text.at[:text.len]))
}
@(private)
call_reply_data :: proc "c" (data, user: rawptr, ok: bool, text: Raw_Str) {
	context = handler_context
	(cast(proc(ok: bool, text: string, data: rawptr))data)(ok, string(text.at[:text.len]), user)
}
// Runs `js` and tells `reply` its value as JSON (ok) or its error, later;
// with `data`, handed it back.
web_eval :: proc {web_eval_plain, web_eval_data}
web_eval_plain :: proc(w: Web, js: string, reply: proc(ok: bool, value: string)) {
	zgx_web_eval(rawptr(w), raw_str(js), call_reply, rawptr(reply), nil, nil)
}
web_eval_data :: proc(w: Web, js: string, reply: proc(ok: bool, value: string, data: ^$T), data: ^T) {
	zgx_web_eval(rawptr(w), raw_str(js), call_reply_data, rawptr(reply), data, nil)
}
// Forgets `url`'s site, as a browser's "Remove site data", for every page
// on its profile: `done` hears how many records went, or the error; with
// `data`, handed it back.
web_clear_site_data :: proc {web_clear_site_data_plain, web_clear_site_data_data}
web_clear_site_data_plain :: proc(w: Web, url: string, done: proc(ok: bool, count_or_error: string)) {
	zgx_web_clear_site_data(rawptr(w), raw_str(url), call_reply, rawptr(done), nil, nil)
}
web_clear_site_data_data :: proc(w: Web, url: string, done: proc(ok: bool, count_or_error: string, data: ^$T), data: ^T) {
	zgx_web_clear_site_data(rawptr(w), raw_str(url), call_reply_data, rawptr(done), data, nil)
}
@(private)
call_snapshot :: proc "c" (data, _: rawptr, ok: bool, width, height: u32, rgba: [^]u8, n: uint) {
	context = handler_context
	f := cast(proc(ok: bool, p: Pixels, error: string))data
	if ok {f(true, {int(width), int(height), rgba[:n]}, "")} else {f(false, {}, string(rgba[:n]))}
}
@(private)
call_snapshot_data :: proc "c" (data, user: rawptr, ok: bool, width, height: u32, rgba: [^]u8, n: uint) {
	context = handler_context
	f := cast(proc(ok: bool, p: Pixels, error: string, data: rawptr))data
	if ok {f(true, {int(width), int(height), rgba[:n]}, "", user)} else {f(false, {}, string(rgba[:n]), user)}
}
// Its pixels (lent for the call) to `reply`, later: what shows, or the
// whole document (not on macOS); with `data`, handed it back.
web_snapshot :: proc {web_snapshot_plain, web_snapshot_data}
web_snapshot_plain :: proc(w: Web, reply: proc(ok: bool, p: Pixels, error: string), full_page := false) {
	zgx_web_snapshot(rawptr(w), full_page, call_snapshot, rawptr(reply), nil, nil)
}
web_snapshot_data :: proc(w: Web, reply: proc(ok: bool, p: Pixels, error: string, data: ^$T), data: ^T, full_page := false) {
	zgx_web_snapshot(rawptr(w), full_page, call_snapshot_data, rawptr(reply), data, nil)
}

// Its events.
Web_Event_Kind :: enum u32 {
	Started,
	Committed,
	Finished,
	Failed,
	Url_Changed,
	Title,
	Message,
	New_Window,
	Process_Ended,
	Favicon,
	Unresponsive,
	Responsive,
	Visited,
}
// `url` where it has one; `text` a failure's error, the title, a message's
// JSON, or a visit's title; `origin` and `main_frame` who sent a message:
// check before acting on it.
Web_Event :: struct {
	kind:              Web_Event_Kind,
	url, text, origin: string,
	main_frame:        bool,
}
@(private)
Raw_Web_Event :: struct {
	kind:              u32,
	url, text, origin: Raw_Str,
	main_frame:        bool,
}
@(private)
web_event_of :: proc "contextless" (e: ^Raw_Web_Event) -> Web_Event {
	return {
		kind       = Web_Event_Kind(e.kind),
		url        = string(e.url.at[:e.url.len]),
		text       = string(e.text.at[:e.text.len]),
		origin     = string(e.origin.at[:e.origin.len]),
		main_frame = e.main_frame,
	}
}
@(private)
call_web_event :: proc "c" (data, _: rawptr, e: ^Raw_Web_Event) {
	context = handler_context
	(cast(proc(e: Web_Event))data)(web_event_of(e))
}
@(private)
call_web_event_data :: proc "c" (data, user: rawptr, e: ^Raw_Web_Event) {
	context = handler_context
	(cast(proc(e: Web_Event, data: rawptr))data)(web_event_of(e), user)
}
// Its events to `handler` (texts lent for the call), in place of the last;
// nil: none. With `data`, handed back with each: which page, and the app's
// state for it.
on_web_event :: proc {on_web_event_plain, on_web_event_data}
on_web_event_plain :: proc(w: Web, handler: proc(e: Web_Event)) {
	zgx_web_on_event(rawptr(w), call_web_event if handler != nil else nil, rawptr(handler), nil, nil)
}
on_web_event_data :: proc(w: Web, handler: proc(e: Web_Event, data: ^$T), data: ^T) {
	zgx_web_on_event(rawptr(w), call_web_event_data if handler != nil else nil, rawptr(handler), data, nil)
}
// Tells its handler `e` as its engine would: for tests, where a page has
// no engine to tell it.
web_tell :: proc(w: Web, e: Web_Event) {
	raw := Raw_Web_Event{u32(e.kind), raw_str(e.url), raw_str(e.text), raw_str(e.origin), e.main_frame}
	zgx_web_tell(rawptr(w), &raw)
}

// A download a page started: save it (`save_download`) or not
// (`cancel_download`), once, now or later.
Download :: struct {
	request:         rawptr,
	url, name, mime: string,
}
@(private)
call_download :: proc "c" (data, _: rawptr, request: rawptr, url, name, mime: Raw_Str) {
	context = handler_context
	(cast(proc(d: Download))data)({request, string(url.at[:url.len]), string(name.at[:name.len]), string(mime.at[:mime.len])})
}
@(private)
call_download_data :: proc "c" (data, user: rawptr, request: rawptr, url, name, mime: Raw_Str) {
	context = handler_context
	d := Download{request, string(url.at[:url.len]), string(name.at[:name.len]), string(mime.at[:mime.len])}
	(cast(proc(d: Download, data: rawptr))data)(d, user)
}
// Downloads go to `handler` (texts lent for the call; with `data`, handed
// back with each); nil: none is saved.
on_web_download :: proc {on_web_download_plain, on_web_download_data}
on_web_download_plain :: proc(w: Web, handler: proc(d: Download)) {
	zgx_web_on_download(rawptr(w), call_download if handler != nil else nil, rawptr(handler), nil, nil)
}
on_web_download_data :: proc(w: Web, handler: proc(d: Download, data: ^$T), data: ^T) {
	zgx_web_on_download(rawptr(w), call_download_data if handler != nil else nil, rawptr(handler), data, nil)
}
Download_State :: enum u32 {
	Progress,
	Finished,
	Failed,
}
@(private)
call_download_status :: proc "c" (data, _: rawptr, state: u32, received: u64, total: i64, error: Raw_Str) {
	context = handler_context
	(cast(proc(state: Download_State, received: u64, total: i64, error: string))data)(Download_State(state), received, total, string(error.at[:error.len]))
}
@(private)
call_download_status_data :: proc "c" (data, user: rawptr, state: u32, received: u64, total: i64, error: Raw_Str) {
	context = handler_context
	(cast(proc(state: Download_State, received: u64, total: i64, error: string, data: rawptr))data)(Download_State(state), received, total, string(error.at[:error.len]), user)
}
// Saves it at `path`, `status` (if given) hearing how it goes: bytes
// `received` of `total` (-1 unknown), then finished or failed; with
// `data`, handed it back.
save_download :: proc {save_download_plain, save_download_data}
save_download_plain :: proc(d: Download, path: string, status: proc(state: Download_State, received: u64, total: i64, error: string) = nil) {
	zgx_web_download_save(d.request, raw_str(path), call_download_status if status != nil else nil, rawptr(status), nil, nil)
}
save_download_data :: proc(d: Download, path: string, status: proc(state: Download_State, received: u64, total: i64, error: string, data: ^$T), data: ^T) {
	zgx_web_download_save(d.request, raw_str(path), call_download_status_data if status != nil else nil, rawptr(status), data, nil)
}
cancel_download :: proc(d: Download) {zgx_web_download_cancel(d.request)}

// What is in front of the terminals, for an app keeping shells in a session
// server of its own: its terminals' own child only relays, so the app says.

// The program in front of a terminal's session: as it presents itself, its
// id, whether it is the shell itself at rest, and what it reports doing.
Foreground_Process :: struct {
	name:   string,
	pid:    u32,
	idle:   bool,
	status: Maybe(Program_Status),
}
@(private)
Raw_Foreground :: struct {
	name:       Raw_Str,
	pid:        u32,
	idle:       bool,
	has_status: bool,
	status:     Raw_Program_Status,
}
@(private, thread_local)
term_resolver: proc(pid: u32) -> Maybe(Foreground_Process)
@(private)
call_resolve :: proc "c" (_, _: rawptr, pid: u32, out: ^Raw_Foreground) -> bool {
	context = handler_context
	front, ok := term_resolver(pid).?
	if !ok {return false}
	out.name, out.pid, out.idle = raw_str(front.name), front.pid, front.idle
	if s, has := front.status.?; has {
		out.has_status = true
		out.status = {u32(s.state), i32(s.progress), s.child_blocked, s.since_ms, raw_str(s.kind), raw_str(s.app), raw_str(s.title), raw_str(s.msg)}
	}
	return true
}
// How to see through a terminal's foreground process (given the pid the
// terminal sees): a process replaces what the terminal reports, nil keeps
// it. Asked on the UI thread, about twice a second per terminal unless
// `term_processes_pushed`, and as one is asked to close. Its texts are read
// at once.
resolve_term_processes :: proc(resolver: proc(pid: u32) -> Maybe(Foreground_Process)) {
	term_resolver = resolver
	zgx_term_resolve_processes(call_resolve, nil, nil, nil)
}
// Whether the app says each time what is in front changes
// (`term_processes_changed`): they aren't polled then.
term_processes_pushed :: proc(pushed: bool) {zgx_term_processes_pushed(pushed)}
// What is in front may have changed: each terminal asks again. From any
// thread.
term_processes_changed :: proc() {zgx_term_processes_changed()}

// Terminal sessions of the app's own: a shell on a pseudoterminal and its
// screen, with no view, for an app that keeps shells running apart from
// what shows them.
Session :: distinct rawptr
// How a session starts: as `Term_Options`, and how many lines of
// scrollback it keeps (0: 10,000).
Session_Options :: struct {
	command, cwd: string,
	env:          [][2]string,
	scrollback:   int,
}
@(private)
Raw_Session_Options :: struct {
	command, cwd: Raw_Str,
	env:          [^]Raw_Str,
	env_len:      uint,
	scrollback:   uint,
}
// A grid's size in cells, and a cell's in pixels (0 unknown).
Grid_Size :: struct {
	columns, rows, cell_width, cell_height: u16,
}
@(private)
call_wake :: proc "c" (data, _: rawptr) {
	context = runtime.default_context()
	(cast(proc())data)()
}
// A session needs no interface: what it calls back during a call runs in
// the caller's context, not the interface's.
@(private)
Called :: struct {
	ctx:  runtime.Context,
	data: rawptr,
}
@(private)
call_error :: proc "c" (data, _: rawptr, at: [^]u8, n: uint) {
	called := (^Called)(data)
	context = called.ctx
	(^string)(called.data)^ = strings.clone(string(at[:n]), context.temp_allocator)
}
@(private)
call_text :: proc "c" (data, _: rawptr, at: [^]u8, n: uint) {
	called := (^Called)(data)
	context = called.ctx
	into := (^Read_Into)(called.data)
	into.text = strings.clone(string(at[:n]), into.allocator)
}
// Starts `o`'s command (empty: the login shell) on a pseudoterminal of
// `size`. `wake` is called from the session's own thread when there is
// something to read and the app hasn't been told since it last read
// (`session_events`): post to the UI thread from it. Not ok, with why, if
// it couldn't start.
spawn_session :: proc(o: Session_Options, size: Grid_Size, wake: proc() = nil) -> (s: Session, error: string, ok: bool) {
	env := make([]Raw_Str, 2 * len(o.env), context.temp_allocator)
	for pair, i in o.env {
		env[2 * i], env[2 * i + 1] = raw_str(pair[0]), raw_str(pair[1])
	}
	raw := Raw_Session_Options{raw_str(o.command), raw_str(o.cwd), raw_data(env), uint(len(o.env)), uint(o.scrollback)}
	size := size
	called := Called{context, &error}
	s = Session(zgx_session_spawn(&raw, &size, call_wake if wake != nil else nil, rawptr(wake), nil, nil, call_error, &called))
	return s, error, s != nil
}
// Hangs up its shell and lets it go.
release_session :: proc(s: Session) {zgx_session_release(rawptr(s))}
// Sends `text` to its program, as typed ("ls\r" runs ls).
session_write :: proc(s: Session, text: string) {zgx_session_write(rawptr(s), raw_data(text), uint(len(text)))}
// Gives its grid a new size: the screen reflows and the program is told.
session_resize :: proc(s: Session, size: Grid_Size) {
	size := size
	zgx_session_resize(rawptr(s), &size)
}
session_size :: proc(s: Session) -> (size: Grid_Size) {
	zgx_session_size(rawptr(s), &size)
	return
}
// A terminal's default colours, each 0xRRGGBB: the sixteen ANSI colours
// (black, red, green, yellow, blue, magenta, cyan, white, then bright),
// text, behind it, and the cursor.
Term_Palette :: struct {
	ansi:                          [16]u32,
	foreground, background, cursor: u32,
}
// What programs asking (OSC 4, 10, 11) are told are its default colours:
// the ones the app draws it with.
session_set_palette :: proc(s: Session, palette: Term_Palette) {
	palette := palette
	zgx_session_set_palette(rawptr(s), &palette)
}
// The colour, 0xRRGGBB, at `index` as programs number them: 0-15 ANSI,
// 16-231 the cube, 232-255 greys, then foreground 256, background 257,
// cursor 258, the ANSI eight dimmed 259-266, bright foreground 267 and dim
// foreground 268 (any other, the foreground).
term_palette_color :: proc(p: Term_Palette, index: int) -> u32 {
	dim :: proc(c: u32) -> u32 {
		return (c >> 16 & 0xff) * 2 / 3 << 16 | (c >> 8 & 0xff) * 2 / 3 << 8 | (c & 0xff) * 2 / 3
	}
	switch index {
	case 0 ..< 16:
		return p.ansi[index]
	case 16 ..< 232:
		level :: proc(v: int) -> u32 {return 0 if v == 0 else u32(v * 40 + 55)}
		i := index - 16
		return level(i / 36) << 16 | level(i / 6 % 6) << 8 | level(i % 6)
	case 232 ..< 256:
		grey := u32((index - 232) * 10 + 8)
		return grey << 16 | grey << 8 | grey
	case 257:
		return p.background
	case 258:
		return p.cursor
	case 259 ..< 267:
		return dim(p.ansi[index - 259])
	case 268:
		return dim(p.foreground)
	}
	return p.foreground
}
// A program's progress report (OSC 9;4).
Session_Progress :: enum u32 {
	Over,
	Set,
	Failed,
	Under_Way,
	Paused,
}
Session_Event_Kind :: enum u32 {
	Title,
	Pwd,
	Bell,
	Progress,
	Command_Finished,
	Notification,
	Clipboard_Store,
	Clipboard_Read,
	Exited,
}
// A program's request to read the clipboard: answer it once
// (`answer_session_clipboard`).
Session_Clipboard :: distinct rawptr
// What happened: `text` the title, directory, a notification's title or
// what went on the clipboard, `body` a notification's; `code` an exit code
// (a command's if `has_code`); `progress` and `value` (0 to 100, -1 none)
// a progress report; `request` a clipboard read's.
Session_Event :: struct {
	kind:        Session_Event_Kind,
	text, body:  string,
	code:        int,
	has_code:    bool,
	progress:    Session_Progress,
	value:       int,
	duration_ms: f64,
	request:     Session_Clipboard,
}
@(private)
Raw_Session_Event :: struct {
	kind:        u32,
	text, body:  Raw_Str,
	code:        i64,
	has_code:    bool,
	progress:    u32,
	value:       i32,
	duration_ms: f64,
	request:     rawptr,
}
@(private)
call_session_event :: proc "c" (data, _: rawptr, e: ^Raw_Session_Event) {
	called := (^Called)(data)
	context = called.ctx
	(cast(proc(e: Session_Event))called.data)({
		kind        = Session_Event_Kind(e.kind),
		text        = string(e.text.at[:e.text.len]),
		body        = string(e.body.at[:e.body.len]),
		code        = int(e.code),
		has_code    = e.has_code,
		progress    = Session_Progress(e.progress),
		value       = int(e.value),
		duration_ms = e.duration_ms,
		request     = Session_Clipboard(e.request),
	})
}
// What happened since the last call, in order, each to `handler` (texts
// lent for the call); it wakes the app again on the next change after
// this.
session_events :: proc(s: Session, handler: proc(e: Session_Event)) {
	called := Called{context, rawptr(handler)}
	zgx_session_events(rawptr(s), call_session_event, &called, nil)
}
// Answers a program's clipboard read: `allow` gives it `text`.
answer_session_clipboard :: proc(s: Session, r: Session_Clipboard, allow: bool, text := "") {
	zgx_session_answer_clipboard(rawptr(s), rawptr(r), allow, raw_str(text))
}
// The shell's process id.
session_pid :: proc(s: Session) -> u32 {return u32(zgx_session_num(rawptr(s), 0))}
// The process in front (the shell when nothing else runs; 0 unknown).
session_foreground_pid :: proc(s: Session) -> u32 {return u32(zgx_session_num(rawptr(s), 1))}
// Only the shell runs: closing ends nothing else.
session_idle :: proc(s: Session) -> bool {return zgx_session_num(rawptr(s), 2) != 0}
session_exited :: proc(s: Session) -> (code: int, ok: bool) {
	c := zgx_session_num(rawptr(s), 3)
	return int(c) if c == c else 0, c == c
}
// Whether pictures programs send (kitty graphics, sixel) can arrive.
session_shows_pictures :: proc(s: Session) -> bool {return zgx_session_num(rawptr(s), 4) != 0}
// The text its screen shows, a line a row, trailing blanks trimmed.
session_screen :: proc(s: Session, allocator := context.temp_allocator) -> string {
	into := Read_Into{allocator = allocator}
	called := Called{context, &into}
	zgx_session_screen(rawptr(s), call_text, &called, nil)
	return into.text
}
// A process's name as it presents itself ("claude", "vim", "zsh"), as a
// tab's title shows it; empty if it can't be read.
process_name :: proc(pid: u32, allocator := context.temp_allocator) -> string {
	into := Read_Into{allocator = allocator}
	called := Called{context, &into}
	zgx_process_name(pid, call_text, &called, nil)
	return into.text
}
