// Windows: the app's own and others it opens, their states, what they do,
// the app's menus and what the system tells it (Luau's `ui.window`,
// `ui.windows`, `ui.host_view`; Rust's zgx_desktop).
//
// A window is a number (`Window_Id`): the app's (`main_window()`, or 0 in
// any proc taking one), each one opened, or a headless interface's stand-in.
// Its states are lent while it is open, made as first asked:
//
//	ui.show(ui.window_active(), {ui.text({"Keys come here"})})
//	settings_open := ui.state(false)
//	ui.window(settings_open, {title = "Settings", width = 420, height = 300}, settings)
//
// Every window shares the app's runtime: state one shows, the others follow.
//
// This area's numbers are `generated_windows_area.odin`'s, its C functions
// `crates/zgx-c/src/windows.rs`'s (declared in foreign.odin, whose
// `foreign import` is its file's alone), its
// views `zgx_script::native::areas::windows`'s; what it still lacks of Luau's
// API is `bindings/odin/parity/windows.txt`'s.
package zgx

import "base:runtime"
import "core:strings"

// A window: 0 is the app's own (or none, before an app or headless
// interface is made).
Window_Id :: distinct u64

// The app's window (or the newest headless interface's).
main_window :: proc() -> Window_Id {return Window_Id(zgx_window_main())}
@(private)
win_of :: #force_inline proc(w: Window_Id) -> u64 {return u64(w) if w != 0 else zgx_window_main()}
// Whether window `w` is open.
window_open :: proc(w: Window_Id = 0) -> bool {return zgx_window_open_now(win_of(w))}

// States, each lent while the window is open.

// Whether it is the active window, its keys going to it: followed,
// read-only.
window_active :: proc(w: Window_Id = 0) -> Bool {return Bool(zgx_window_bool(win_of(w), 0))}
// Whether it shows (not hidden, minimized or covered): what arrives while
// it doesn't is worth a notification or a badge. Followed, read-only.
window_shown :: proc(w: Window_Id = 0) -> Bool {return Bool(zgx_window_bool(win_of(w), 1))}
// Whether it is in full screen, however it went in or out. Read-only.
window_full_screen :: proc(w: Window_Id = 0) -> Bool {return Bool(zgx_window_bool(win_of(w), 2))}
// Whether it is maximized. Read-only.
window_maximized :: proc(w: Window_Id = 0) -> Bool {return Bool(zgx_window_bool(win_of(w), 3))}
// Whether it shows: set true, a window made hidden (`visible = false`)
// shows whole, at once; false hides it.
window_visible :: proc(w: Window_Id = 0) -> Bool {return Bool(zgx_window_bool(win_of(w), 4))}
// Whether Cmd/Ctrl +, - and 0 zoom it (true unless set false).
window_zoomable :: proc(w: Window_Id = 0) -> Bool {return Bool(zgx_window_bool(win_of(w), 5))}
// Its zoom, as a browser's page zoom: 1 at 100%. Its keys change it;
// set, it zooms the window (within 0.25 to 5).
window_zoom :: proc(w: Window_Id = 0) -> Num {return Num(zgx_window_num(win_of(w), 0))}
// Its size in points, followed, read-only: for what layout can't decide (a
// sidebar collapsing below a width). Sizes themselves are layout's.
window_size :: proc(w: Window_Id = 0) -> (width, height: Num) {
	return Num(zgx_window_num(win_of(w), 1)), Num(zgx_window_num(win_of(w), 2))
}

// A rect: x, y, width and height.
Rect :: [4]f32

// Where the app may draw in its title bar, in points (the strip an inset or
// hidden title bar leaves, less the window's own buttons, as the web's
// Window Controls Overlay gives it): none for a standard title bar, in full
// screen, and where the platform doesn't say. Followed where read in a
// computed value or an effect, as the rest below.
window_titlebar_area :: proc(w: Window_Id = 0) -> (r: Rect, ok: bool) {
	ok = zgx_window_rect(win_of(w), 0, &r)
	return
}
// The window's own buttons in that strip: none where it has none.
window_controls :: proc(w: Window_Id = 0) -> (r: Rect, ok: bool) {
	ok = zgx_window_rect(win_of(w), 1, &r)
	return
}

// Where a window is on the desktop: its client area's top left (if the
// platform says: not on Wayland) and its size, in physical pixels.
Window_Bounds :: struct {
	position: Maybe([2]i32),
	size:     [2]u32,
}
window_bounds :: proc(w: Window_Id = 0) -> (b: Window_Bounds, ok: bool) {
	r: Rect
	ok = zgx_window_rect(win_of(w), 2, &r)
	if !ok {return}
	if r[0] == r[0] {b.position = [2]i32{i32(r[0]), i32(r[1])}}
	b.size = {u32(r[2]), u32(r[3])}
	return
}

// A window going into full screen or out, as macOS animates it, and about
// how many seconds it takes.
Full_Screen_Transition :: struct {
	entering: bool,
	duration: f64,
}
// While it goes (never on Linux and Windows).
window_full_screen_transition :: proc(w: Window_Id = 0) -> (t: Full_Screen_Transition, ok: bool) {
	phase := zgx_window_transition(win_of(w), &t.duration)
	return {phase == 1, t.duration}, phase != 0
}

Popup_Kind :: enum u32 {
	Menu,
	Popover,
	Tooltip,
	Other,
}
Popup :: struct {
	rect: Rect,
	kind: Popup_Kind,
}
// Its open menus, popovers and tooltips, in window points, as of its last
// layout (made with `allocator`).
window_popups :: proc(w: Window_Id = 0, allocator := context.temp_allocator) -> []Popup {
	room: [8]Popup
	n := int(zgx_window_popups(win_of(w), &room[0], len(room)))
	out := make([]Popup, n, allocator)
	if n <= len(room) {
		copy(out, room[:n])
	} else {
		zgx_window_popups(win_of(w), raw_data(out), uint(n))
	}
	return out
}

// Keeps showing the window's frame while what it changes to comes (a page
// opened before its content has arrived), for up to `ms` milliseconds (at
// most 250), until `release_frames`: what changed then shows whole.
hold_frames :: proc(ms: f64, w: Window_Id = 0) {zgx_window_hold_frames(win_of(w), ms)}
release_frames :: proc(w: Window_Id = 0) {zgx_window_hold_frames(win_of(w), 0)}

// Find in page: the window's find bar (Command-F, Control-F elsewhere) as
// an app's own menu or toolbar drives it (Luau's `ui.find_in_page`).

// Opens the bar, or focuses it; false while find is off.
find_open :: proc(w: Window_Id = 0) -> bool {return zgx_window_find(win_of(w), 0, nil, 0)}
// Closes it: its marks go, the current match selected where it can be.
find_close :: proc(w: Window_Id = 0) {zgx_window_find(win_of(w), 1, nil, 0)}
// Finds `query` (case and accents ignored), its first match current and in
// view.
find_query :: proc(query: string, w: Window_Id = 0) {zgx_window_find(win_of(w), 2, raw_data(query), uint(len(query)))}
// Finds what is selected, as ⌘E does; false with nothing selected.
find_use_selection :: proc(w: Window_Id = 0) -> bool {return zgx_window_find(win_of(w), 3, nil, 0)}
// The next match current (wrapping) and in view.
find_next :: proc(w: Window_Id = 0) {zgx_window_find(win_of(w), 4, nil, 0)}
// The match before current (wrapping) and in view.
find_previous :: proc(w: Window_Id = 0) {zgx_window_find(win_of(w), 5, nil, 0)}
// Whether Command-F opens find in the window: on unless the app turns it
// off (to bind the key itself).
find_enabled :: proc(on: bool, w: Window_Id = 0) {zgx_window_find(win_of(w), 6 if on else 7, nil, 0)}
@(private)
Raw_Find_Status :: struct {
	open, done: bool,
	count:      u64,
	current:    i64,
}
// What the bar shows: whether it is open, what it looks for, the matches
// found so far (`done` once every list's rows are counted) and the current
// one, from 0 (-1 for none).
Find_Status :: struct {
	open, done: bool,
	query:      string,
	count:      int,
	current:    int,
}
// The bar's status, its query made with `allocator`.
find_status :: proc(w: Window_Id = 0, allocator := context.temp_allocator) -> (status: Find_Status, ok: bool) {
	raw: Raw_Find_Status
	into := Read_Into{allocator = allocator}
	ok = zgx_window_find_status(win_of(w), &raw, read_into, &into, nil)
	return {raw.open, raw.done, into.text, int(raw.count), int(raw.current)}, ok
}

// What the platform lets a window do, so an app offers only what works.
Window_Capabilities :: struct {
	global_position, placement, interactive_drag, native_fullscreen: bool,
	// The system blurs what is behind glass, and behind a popup's panel.
	blur_behind, popup_blur_behind:                                   bool,
	// How much of what is behind it the blur lets through (thousandths),
	// and what it adds.
	blur_pass:                                                        u16,
	blur_lift:                                                        u8,
}
@(private)
Raw_Window_Info :: struct {
	display:       i32,
	corner_radius: f64,
	caps:          [6]bool,
	blur_pass:     u16,
	blur_lift:     u8,
}
// A window's display (its place among `displays()`, -1 unknown), corner
// radius in points and capabilities. Followed.
Window_Info :: struct {
	display:       int,
	corner_radius: f64,
	capabilities:  Window_Capabilities,
}
window_info :: proc(w: Window_Id = 0) -> (info: Window_Info, ok: bool) {
	raw: Raw_Window_Info
	ok = zgx_window_info_get(win_of(w), &raw)
	c := raw.caps
	return {int(raw.display), raw.corner_radius, {c[0], c[1], c[2], c[3], c[4], c[5], raw.blur_pass, raw.blur_lift}}, ok
}
// Why its last placement or drag was refused (made with `allocator`).
window_last_error :: proc(w: Window_Id = 0, allocator := context.temp_allocator) -> (why: string, ok: bool) {
	into := Read_Into{allocator = allocator}
	ok = zgx_window_last_error(win_of(w), read_into, &into, nil)
	return into.text, ok
}

// A display, as the platform reports it: physical pixels.
Display_Info :: struct {
	index:      int,
	name:       string,
	position:   [2]i32,
	size:       [2]u32,
	scale:      f64,
	// 0: not reported.
	refresh_hz: f64,
	primary:    bool,
}
@(private)
Raw_Display :: struct {
	index:         u32,
	name:          Raw_Str,
	x, y:          i32,
	width, height: u32,
	scale:         f64,
	refresh_hz:    f64,
	primary:       bool,
}
@(private)
Displays_Into :: struct {
	out:       []Display_Info,
	allocator: runtime.Allocator,
}
@(private)
call_displays :: proc "c" (data, _: rawptr, at: [^]Raw_Display, count: uint) {
	context = handler_context
	into := cast(^Displays_Into)data
	into.out = make([]Display_Info, count, into.allocator)
	for i in 0 ..< int(count) {
		d := at[i]
		into.out[i] = {int(d.index), strings.clone(string(d.name.at[:d.name.len]), into.allocator), {d.x, d.y}, {d.width, d.height}, d.scale, d.refresh_hz, d.primary}
	}
}
// The displays connected, as window `w` last read them. Followed.
displays :: proc(w: Window_Id = 0, allocator := context.temp_allocator) -> []Display_Info {
	into := Displays_Into{allocator = allocator}
	zgx_window_displays(win_of(w), call_displays, &into, nil)
	return into.out
}

// What a window does.

set_window_full_screen :: proc(on: bool, w: Window_Id = 0) {zgx_window_set_flag(win_of(w), 0, on)}
set_window_minimized :: proc(on: bool, w: Window_Id = 0) {zgx_window_set_flag(win_of(w), 1, on)}
set_window_maximized :: proc(on: bool, w: Window_Id = 0) {zgx_window_set_flag(win_of(w), 2, on)}
// Shows or hides it (as setting `window_visible` does).
set_window_visible :: proc(on: bool, w: Window_Id = 0) {zgx_window_set_flag(win_of(w), 3, on)}
// The platform's frame and title bar.
set_window_decorations :: proc(on: bool, w: Window_Id = 0) {zgx_window_set_flag(win_of(w), 4, on)}
set_window_shadow :: proc(on: bool, w: Window_Id = 0) {zgx_window_set_flag(win_of(w), 5, on)}
// The real pointer passes through to what is behind it.
set_window_pointer_passthrough :: proc(on: bool, w: Window_Id = 0) {zgx_window_set_flag(win_of(w), 6, on)}
set_window_level :: proc(level: Window_Level, w: Window_Id = 0) {zgx_window_set_flag(win_of(w), 7, level == .Always_On_Top)}
// Its content's size in points.
set_window_size :: proc(width, height: f64, w: Window_Id = 0) {zgx_window_set_size(win_of(w), 0, width, height)}
// The smallest and largest the person can resize it to (0 by 0: no limit).
set_window_min_size :: proc(width, height: f64, w: Window_Id = 0) {zgx_window_set_size(win_of(w), 1, width, height)}
set_window_max_size :: proc(width, height: f64, w: Window_Id = 0) {zgx_window_set_size(win_of(w), 2, width, height)}
// Moves and resizes it (physical pixels; no position: the platform's).
set_window_bounds :: proc(b: Window_Bounds, w: Window_Id = 0) {
	p, placed := b.position.?
	zgx_window_set_bounds(win_of(w), p[0], p[1], b.size[0], b.size[1], placed)
}
set_window_title :: proc(title: string, w: Window_Id = 0) {zgx_window_set_title(win_of(w), raw_data(title), uint(len(title)))}
// The glass behind it, or none.
set_window_glass :: proc(glass: Maybe(Glass), w: Window_Id = 0) {
	g, on := glass.?
	zgx_window_set_glass(win_of(w), u32(g.material) + 1 if on else 0, g.plain)
}
Appearance :: enum u32 {
	System,
	Light,
	Dark,
}
// Shown light or dark whatever the system shows (its title bar, and themes
// following the system), or as the system does.
set_window_appearance :: proc(a: Appearance, w: Window_Id = 0) {zgx_window_set_appearance(win_of(w), u32(a))}
// Frames a second at most (0: the display's).
set_window_frame_rate :: proc(hz: f64, w: Window_Id = 0) {zgx_window_set_frame_rate(win_of(w), hz)}
// Asks to be the active window (focus stealing prevention may refuse).
focus_window :: proc(w: Window_Id = 0) {zgx_window_do(win_of(w), 0)}
// Starts a native move, from a press on a custom title bar.
drag_window :: proc(w: Window_Id = 0) {zgx_window_do(win_of(w), 1)}
// Closes it as its close button does (`ask`), or at once.
close_window :: proc(w: Window_Id = 0, ask := false) {zgx_window_do(win_of(w), 2 if ask else 3)}
// Repaints all of it on its next frame (what changed repaints itself).
redraw_window :: proc(w: Window_Id = 0) {zgx_window_do(win_of(w), 5)}
@(private)
call_close :: proc "c" (data, _: rawptr) -> bool {
	context = handler_context
	return (cast(proc() -> bool)data)()
}
// Called while a window's content is built (its build proc, `run`'s for
// the first): `handler` is asked as the window is asked to close (its
// close button, `close_window(ask = true)`, the app menu's Quit), false
// keeping it open, as while asking about unsaved work. In place of one
// before; not ok outside a window's build (headless).
on_close_request :: proc {on_close_request_plain, on_close_request_data}
on_close_request_plain :: proc(handler: proc() -> bool) -> bool {
	return zgx_window_on_close_request(call_close, rawptr(handler), nil, nil)
}
// With `data` (its document), handed back.
on_close_request_data :: proc(handler: proc(data: ^$T) -> bool, data: ^T) -> bool {
	return zgx_window_on_close_request(call_close_data, rawptr(handler), data, nil)
}
@(private)
call_close_data :: proc "c" (data, user: rawptr) -> bool {
	context = handler_context
	return (cast(proc(_: rawptr) -> bool)data)(user)
}
// Called while a window's content is built: `handler` runs once as it
// closes, before its states go (each given runs, in order). A session's
// end on macOS closes windows without asking: save here. Not ok outside a
// window's build (headless).
on_window_closed :: proc {on_window_closed_plain, on_window_closed_data}
on_window_closed_plain :: proc(handler: proc()) -> bool {
	return zgx_window_on_closed(call_plain, rawptr(handler), nil, nil)
}
// With `data` (what it saves), handed back.
on_window_closed_data :: proc(handler: proc(data: ^$T), data: ^T) -> bool {
	return zgx_window_on_closed(call_with_data, rawptr(handler), data, nil)
}
@(private)
call_with_data :: proc "c" (data, user: rawptr) {
	context = handler_context
	(cast(proc(_: rawptr))data)(user)
}
// Reads its bounds and displays again.
refresh_window_info :: proc(w: Window_Id = 0) {zgx_window_do(win_of(w), 4)}

// Opening windows.

Titlebar :: enum u32 {
	Standard,
	// Content runs under a see-through title bar (`window_titlebar_area`).
	Inset,
	Hidden,
}
Glass_Material :: enum u32 {
	Hud,
	Liquid,
	Under_Window_Background,
	Under_Page_Background,
	Window_Background,
	Content_Background,
	Titlebar,
	Header_View,
	Sidebar,
	Menu,
	Popover,
	Sheet,
	Tool_Tip,
	Full_Screen_Ui,
	Selection,
}
// The desktop blurred behind a window: `plain`, the blur alone.
Glass :: struct {
	material: Glass_Material,
	plain:    bool,
}
Window_Level :: enum u32 {
	Normal,
	Always_On_Top,
}
// macOS's window tabs: as the person's setting says, always, or never (a
// window with tabs of its own).
Tabbing :: enum u32 {
	Automatic,
	Preferred,
	Disallowed,
}
// The primary display.
Primary_Display :: struct {}
// Which display a window opens on: its place among `displays()`, its name,
// or the primary one.
Display :: union {
	int,
	string,
	Primary_Display,
}

// A window's options: what isn't given is the default.
Window :: struct {
	title:          string,
	// Points; 960 by 720 if not given.
	width, height:  f64,
	min_width:      f64,
	min_height:     f64,
	max_width:      f64,
	max_height:     f64,
	// Its top left on the desktop, in physical pixels.
	position:       Maybe([2]i32),
	// Its top left this far up and left of the pointer (a tab torn off
	// stays under the grab: `on_drag_outside`'s grab point).
	under_pointer:  Maybe([2]f64),
	display:        Display,
	titlebar:       Titlebar,
	glass:          Maybe(Glass),
	// Each true if not given.
	decorations:    Maybe(bool),
	resizable:      Maybe(bool),
	shadow:         Maybe(bool),
	transparent:    bool,
	fullscreen:     bool,
	// Over the whole display, menu bar and dock included.
	covers_display: bool,
	// false: made hidden (laid out and drawn), shown whole as
	// `window_visible` turns true; or a state it follows.
	visible:        union {
		bool,
		Bool,
	},
	level:          Window_Level,
	tabbing:        Tabbing,
	// The tab group it joins (macOS).
	tabbing_id:     string,
	// Its frame saved under this name, and reopened where it was (macOS).
	frame_autosave: string,
	// Frames a second at most (0: the display's).
	max_frame_rate: f64,
	// A Windows caption's height in points (0: the system's).
	caption_height: f64,
}

@(private)
Raw_Window_Options :: struct {
	title:                                       Raw_Str,
	width, height:                               f64,
	min_width, min_height, max_width, max_height: f64,
	x, y:                                        i32,
	under_x, under_y:                            f64,
	max_frame_rate, caption_height:              f64,
	frame_autosave, tabbing_id:                  Raw_Str,
	display:                                     i32,
	display_name:                                Raw_Str,
	flags, titlebar, glass, tabbing:             u32,
	visible:                                     rawptr,
}
when size_of(rawptr) == 8 {#assert(size_of(Raw_Window_Options) == 184)}
when size_of(rawptr) == 8 {#assert(size_of(Raw_Menu_Entry) == 96)}
when size_of(rawptr) == 8 {#assert(size_of(Raw_Display) == 64)}
when size_of(rawptr) == 8 {#assert(size_of(Raw_Window_Info) == 32)}

@(private)
raw_window :: proc(w: Window) -> (r: Raw_Window_Options) {
	r = {
		title = raw_str(w.title),
		width = w.width,
		height = w.height,
		min_width = w.min_width,
		min_height = w.min_height,
		max_width = w.max_width,
		max_height = w.max_height,
		max_frame_rate = w.max_frame_rate,
		caption_height = w.caption_height,
		frame_autosave = raw_str(w.frame_autosave),
		tabbing_id = raw_str(w.tabbing_id),
		display = -1,
		titlebar = u32(w.titlebar),
		tabbing = u32(w.tabbing),
	}
	set_flag :: proc(r: ^Raw_Window_Options, on: bool, f: u32) {if on {r.flags |= f}}
	set_flag(&r, w.transparent, 1)
	set_flag(&r, !(w.resizable.? or_else true), 2)
	set_flag(&r, !(w.decorations.? or_else true), 4)
	set_flag(&r, w.fullscreen, 8)
	set_flag(&r, !(w.shadow.? or_else true), 16)
	set_flag(&r, w.covers_display, 32)
	set_flag(&r, w.level == .Always_On_Top, 1024)
	if g, ok := w.glass.?; ok {
		r.glass = u32(g.material) + 1
		set_flag(&r, g.plain, 128)
	}
	if p, ok := w.position.?; ok {
		r.x, r.y = p[0], p[1]
		r.flags |= 256
	}
	if u, ok := w.under_pointer.?; ok {
		r.under_x, r.under_y = u[0], u[1]
		r.flags |= 512
	}
	switch d in w.display {
	case int:
		r.display = i32(d)
	case string:
		r.display, r.display_name = -3, raw_str(d)
	case Primary_Display:
		r.display = -2
	}
	switch v in w.visible {
	case bool:
		set_flag(&r, !v, 64)
	case Bool:
		r.visible = rawptr(v)
	}
	return
}

@(private)
Window_Pack :: struct {
	build: proc(data: rawptr, w: Window_Id) -> Node,
	free:  proc(data: rawptr),
	data:  rawptr,
	win:   Window_Id,
}
@(private)
built_window :: proc(p: rawptr) -> Node {
	pack := cast(^Window_Pack)p
	return pack.build(pack.data, pack.win)
}
@(private)
call_window_build :: proc "c" (data, _: rawptr, w: u64) -> Raw_View {
	context = handler_context
	pack := cast(^Window_Pack)data
	pack.win = Window_Id(w)
	return contributed(built_window, pack)
}
@(private)
call_window_free :: proc "c" (data, _: rawptr) {
	context = handler_context
	pack := cast(^Window_Pack)data
	if pack.free != nil {pack.free(pack.data)}
	free(pack, kept_allocator())
}
@(private)
window_pack :: proc(build: proc(data: rawptr, w: Window_Id) -> Node, data: rawptr, free: proc(data: rawptr)) -> ^Window_Pack {
	pack := new(Window_Pack, kept_allocator())
	pack^ = {build = build, free = free, data = data}
	return pack
}
@(private)
plain_build :: proc(data: rawptr, w: Window_Id) -> Node {return (cast(proc(_: Window_Id) -> Node)data)(w)}

// Opens a window now (as the app's loop next turns): `build` makes its
// content, given its number. Its number at once; 0 with no app running.
open_window_plain :: proc(w: Window, build: proc(w: Window_Id) -> Node) -> Window_Id {
	raw := raw_window(w)
	pack := window_pack(plain_build, rawptr(build), nil)
	return Window_Id(zgx_window_open(&raw, call_window_build, pack, nil, call_window_free))
}
// The same, `build` given `data`; `free`, if given, is called with it once
// the window has closed.
open_window_with :: proc(w: Window, build: proc(data: ^$T, w: Window_Id) -> Node, data: ^T, free: proc(data: ^T) = nil) -> Window_Id {
	raw := raw_window(w)
	pack := window_pack(cast(proc(_: rawptr, _: Window_Id) -> Node)build, data, cast(proc(_: rawptr))free)
	return Window_Id(zgx_window_open(&raw, call_window_build, pack, nil, call_window_free))
}
open_window :: proc {
	open_window_plain,
	open_window_with,
}

// A declared window, or item windows: what `forget_window` stops.
Declared_Window :: distinct u64

// A window of the app's own (a settings window), open while `open` is true:
// closing it sets `open` false. `build` makes its content each time it
// opens, given its number. 0 with no app running.
window_plain :: proc(open: Bool, w: Window, build: proc(w: Window_Id) -> Node) -> Declared_Window {
	raw := raw_window(w)
	pack := window_pack(plain_build, rawptr(build), nil)
	return Declared_Window(zgx_window_declare(rawptr(open), &raw, call_window_build, pack, nil, call_window_free))
}
window_with :: proc(open: Bool, w: Window, build: proc(data: ^$T, w: Window_Id) -> Node, data: ^T, free: proc(data: ^T) = nil) -> Declared_Window {
	raw := raw_window(w)
	pack := window_pack(cast(proc(_: rawptr, _: Window_Id) -> Node)build, data, cast(proc(_: rawptr))free)
	return Declared_Window(zgx_window_declare(rawptr(open), &raw, call_window_build, pack, nil, call_window_free))
}
window :: proc {
	window_plain,
	window_with,
}
// Stops a declared window (or item windows) following its state: its
// windows close.
forget_window :: proc(d: Declared_Window) {zgx_window_forget(u64(d))}

// A window for each of a list's items (Luau's `ui.windows`): opened as its
// key appears, closed as it goes. One the person closes calls `on_close`,
// for the app to let its item go (it opens again only once its key has gone
// and come back).
Item_Windows :: struct {
	// How many items.
	count:    Int,
	// Item `index`'s key, unique among them.
	key:      proc(index: int, data: rawptr) -> u64,
	// The window of the item keyed `key`.
	window:   proc(key: u64, data: rawptr) -> Window,
	// Its content.
	build:    proc(key: u64, w: Window_Id, data: rawptr) -> Node,
	on_close: proc(key: u64, data: rawptr),
	data:     rawptr,
}
@(private)
Raw_Item_Windows :: struct {
	count:            rawptr,
	keys:             proc "c" (data, user: rawptr, count: u64, out: [^]u64),
	options:          proc "c" (data, user: rawptr, key: u64, out: ^Raw_Window_Options),
	build:            proc "c" (data, user: rawptr, key: u64, w: u64) -> Raw_View,
	closed:           proc "c" (data, user: rawptr, key: u64),
	data, user:       rawptr,
	free:             Raw_Free,
}
@(private)
Item_Pack :: struct {
	items: Item_Windows,
	key:   u64,
	win:   Window_Id,
}
@(private)
call_item_keys :: proc "c" (data, _: rawptr, count: u64, out: [^]u64) {
	context = handler_context
	p := cast(^Item_Pack)data
	for i in 0 ..< int(count) {out[i] = p.items.key(i, p.items.data)}
}
@(private)
call_item_options :: proc "c" (data, _: rawptr, key: u64, out: ^Raw_Window_Options) {
	context = handler_context
	p := cast(^Item_Pack)data
	// Read as this returns: its texts are the caller's.
	out^ = raw_window(p.items.window(key, p.items.data))
}
@(private)
built_item :: proc(data: rawptr) -> Node {
	p := cast(^Item_Pack)data
	return p.items.build(p.key, p.win, p.items.data)
}
@(private)
call_item_build :: proc "c" (data, _: rawptr, key: u64, w: u64) -> Raw_View {
	context = handler_context
	p := cast(^Item_Pack)data
	p.key, p.win = key, Window_Id(w)
	return contributed(built_item, p)
}
@(private)
call_item_closed :: proc "c" (data, _: rawptr, key: u64) {
	context = handler_context
	p := cast(^Item_Pack)data
	if p.items.on_close != nil {p.items.on_close(key, p.items.data)}
}
@(private)
call_item_free :: proc "c" (data, _: rawptr) {
	context = handler_context
	free(cast(^Item_Pack)data, kept_allocator())
}
windows :: proc(items: Item_Windows) -> Declared_Window {
	pack := new(Item_Pack, kept_allocator())
	pack.items = items
	raw := Raw_Item_Windows{rawptr(items.count), call_item_keys, call_item_options, call_item_build, call_item_closed, pack, nil, call_item_free}
	return Declared_Window(zgx_windows_follow(&raw))
}

// A view the host made in Rust, registered as `name`
// (`zgx_script::host_view`): laid out, clipped and stacked as this tree's
// own, under its popups. Empty while nothing is registered.
host_view :: proc(name: string, args: []Arg = nil) -> Node {
	own := [1]Raw_Prop{string_prop(EXTRA_HOST_VIEW_NAME, name)}
	return node(KIND_HOST_VIEW, args, own[:])
}

// A CoreVideo frame (a `CVPixelBufferRef`: BGRA or full-range NV12,
// IOSurface-backed) shown as it is, its pixels never copied (macOS; empty
// elsewhere): retained while it shows. `label` names it for assistive
// technology.
native_surface_frame :: proc(label: string, pixel_buffer: rawptr, args: []Arg = nil) -> Node {
	own := [2]Raw_Prop{string_prop(EXTRA_LABEL, label), {prop = EXTRA_SURFACE, tag = TAG_INDEX, a = u64(uintptr(pixel_buffer))}}
	return node(KIND_NATIVE_SURFACE, args, own[:])
}
// The frame an `Int` state holds (a `CVPixelBufferRef`'s address), followed
// as it is set: a decoder's or a camera's latest.
native_surface_state :: proc(label: string, pixel_buffer: Int, args: []Arg = nil) -> Node {
	own := [2]Raw_Prop{string_prop(EXTRA_LABEL, label), {prop = EXTRA_SURFACE, tag = TAG_STATE_INT, a = u64(uintptr(pixel_buffer))}}
	return node(KIND_NATIVE_SURFACE, args, own[:])
}
native_surface :: proc {
	native_surface_frame,
	native_surface_state,
}

// Menus: the app's, for every window (macOS's menu bar; elsewhere a window
// shows them with `app_menu_bar`).
//
//	ui.set_menus({
//		{"File", {ui.Menu_Item{label = "New", action = "new", keys = "cmd+n"}, ui.Menu_Separator{}, ui.Standard_Item.Undo}},
//	})
//	ui.on_menu_action(proc(action: string) {if action == "new" {new_file()}})

// The menu whose items lead macOS's application menu (About, Settings…);
// elsewhere a menu like any other.
APPLICATION_MENU :: "Application"

// An item: what it shows, the action it sends (unique), its keys
// ("cmd+shift+n"), and whether it is disabled, a toggle and checked.
Menu_Item :: struct {
	label, action, keys: string,
	disabled:            bool,
	toggle, checked:     bool,
}
Menu_Separator :: struct {}
// A command the platform does for what has focus (a web page's copy too).
Standard_Item :: enum u32 {
	Undo,
	Redo,
	Cut,
	Copy,
	Paste,
	Select_All,
	Toggle_Full_Screen,
}
Menu_Entry :: union {
	Menu_Item,
	// A submenu.
	App_Menu,
	Menu_Separator,
	Standard_Item,
}
App_Menu :: struct {
	label:   string,
	entries: []Menu_Entry,
}

@(private)
Raw_Menu :: struct {
	label:       Raw_Str,
	entries:     [^]Raw_Menu_Entry,
	entries_len: uint,
}
@(private)
Raw_Menu_Entry :: struct {
	kind, flags, standard: u32,
	label, action, keys:   Raw_Str,
	submenu:               Raw_Menu,
}
@(private)
raw_menu :: proc(m: App_Menu) -> Raw_Menu {
	entries := make([]Raw_Menu_Entry, len(m.entries), context.temp_allocator)
	for e, i in m.entries {
		switch v in e {
		case Menu_Item:
			flags: u32
			if v.disabled {flags |= 1}
			if v.toggle || v.checked {flags |= 2}
			if v.checked {flags |= 4}
			entries[i] = {kind = 0, flags = flags, label = raw_str(v.label), action = raw_str(v.action), keys = raw_str(v.keys)}
		case App_Menu:
			entries[i] = {kind = 1, submenu = raw_menu(v)}
		case Menu_Separator:
			entries[i] = {kind = 2}
		case Standard_Item:
			entries[i] = {kind = 3, standard = u32(v)}
		}
	}
	return {raw_str(m.label), raw_data(entries), uint(len(entries))}
}
// Sets the app's menus. What can't be shown is left out: not ok, and why the
// first thing was (lent until the temporary allocator is freed).
set_menus :: proc(menus: []App_Menu) -> (ok: bool, why: string) {
	raw := make([]Raw_Menu, len(menus), context.temp_allocator)
	for m, i in menus {raw[i] = raw_menu(m)}
	into := Read_Into{allocator = context.temp_allocator}
	ok = zgx_set_menus(raw_data(raw), uint(len(raw)), read_into, &into, nil)
	return ok, into.text
}
// `entries` as a native pop-up menu at `x`, `y` (points from the top left
// of the window's content; macOS, elsewhere nothing): a chosen item's
// action goes to `on_menu_action`'s handler, and the press that opened it
// ends as it closes. Not ok without the window (headless).
show_context_menu :: proc(entries: []Menu_Entry, x, y: f64, w: Window_Id = 0) -> bool {
	raw := raw_menu({entries = entries})
	return zgx_window_context_menu(win_of(w), &raw, x, y)
}
// An item's state (by its action): each left as it is if not given.
set_menu_state :: proc(action: string, enabled: Maybe(bool) = nil, checked: Maybe(bool) = nil) -> bool {
	tri :: proc(v: Maybe(bool)) -> u32 {b, ok := v.?; return 2 if !ok else u32(b)}
	return zgx_set_menu_state(raw_data(action), uint(len(action)), tri(enabled), tri(checked))
}
@(private)
call_menu_action :: proc "c" (data, _: rawptr, at: [^]u8, len: uint) {
	context = handler_context
	(cast(proc(_: string))data)(string(at[:len]))
}
// Called with an item's action as it is chosen, in any window (the menu
// bar, `app_menu_bar`, a standard item nothing took); nil hears none.
on_menu_action :: proc {on_menu_action_plain, on_menu_action_data}
on_menu_action_plain :: proc(handler: proc(action: string)) {
	zgx_on_menu_action(call_menu_action if handler != nil else nil, rawptr(handler), nil)
}
// With `data` (the app's state), handed back with each.
on_menu_action_data :: proc(handler: proc(action: string, data: ^$T), data: ^T) {
	zgx_on_menu_action(call_menu_action_data if handler != nil else nil, rawptr(handler), data)
}
@(private)
call_menu_action_data :: proc "c" (data, user: rawptr, at: [^]u8, len: uint) {
	context = handler_context
	(cast(proc(_: string, _: rawptr))data)(string(at[:len]), user)
}
// Whether the platform shows the app's menus itself (macOS).
has_native_app_menu :: proc() -> bool {return zgx_has_native_app_menu()}
// The app's menus as a menu bar in the window (Linux and Windows, or any
// platform that wants one): its items send their actions as the menu
// bar's do.
app_menu_bar :: proc(args: []Arg = nil) -> Node {return host_view("zgx.app_menu_bar", args)}

// A command of the app's: an item in its `menu` ("File" unless given) with
// its `key` ("cmd+shift+n"), which a command palette without commands of its
// own lists, `run` as it is chosen. `separator`: a line in its menu instead.
// `reserved`: its key comes to the app before a focused web page or
// terminal, which otherwise get each key first. The app's menus are those
// `set_menus` sets with its commands added.
//
//	ui.command({id = "settings", title = "Settings…", key = "cmd+,", run = open_settings})
Command :: struct {
	id, title, menu:     string,
	// Its shortcut ("cmd+k"), or a state holding it: the menus rebind as it
	// changes (a shortcut the person set in the app's settings).
	key:                 union {
		string,
		Str,
	},
	separator, reserved: bool,
	run:                 proc(),
}
@(private)
Raw_App_Command :: struct {
	id, title, menu, key: Raw_Str,
	flags:                u32,
	key_state:            rawptr,
}
// Adds `c` (in place of one with its id); not ok without an app or a
// headless interface.
command :: proc(c: Command) -> bool {
	raw := Raw_App_Command{raw_str(c.id), raw_str(c.title), raw_str(c.menu), {}, u32(c.separator) | u32(c.reserved) << 1, nil}
	switch k in c.key {
	case string:
		raw.key = raw_str(k)
	case Str:
		raw.key_state = rawptr(k)
	}
	run: proc "c" (data, user: rawptr) = call_plain if c.run != nil else nil
	return zgx_command_add(&raw, run, rawptr(c.run), nil, nil)
}
remove_command :: proc(id: string) -> bool {return zgx_command_remove(raw_data(id), uint(len(id)))}
// Runs command `id` as its menu item would; whether there is one.
run_command :: proc(id: string) -> bool {return zgx_command_run(raw_data(id), uint(len(id)))}
// The id of the command holding the shortcut `keys` ("cmd+shift+n", its
// parts in any order) now, made with `allocator`: a rebinding's conflict.
shortcut_owner :: proc(keys: string, allocator := context.allocator) -> (id: string, ok: bool) {
	into := Read_Into{allocator = allocator}
	ok = zgx_shortcut_owner(raw_data(keys), uint(len(keys)), read_into, &into, nil)
	return into.text, ok
}

// The app.

// What the system tells the app (with an `application_id`).
App_Event :: enum u32 {
	// Open these URLs (files too, as file URLs).
	Open_Urls,
	// Show a window again: the dock icon was clicked, the app relaunched.
	Reopen,
}
// An app's own options, past its first window's.
App_Options :: struct {
	// A reverse-DNS id ("dev.zgx.notes"): the system then hands the app what
	// it opens with it. One that isn't: `run` returns `RUN_BAD_APPLICATION_ID`.
	application_id: string,
	// Linux's desktop file id.
	desktop_id:     string,
	// Runs on as its last window closes, until `quit`.
	keep_running:   bool,
	// The URLs are lent for the call.
	on_event:       proc(event: App_Event, urls: []string),
}
// `run`'s result when the application id isn't reverse-DNS.
RUN_BAD_APPLICATION_ID :: 2

@(private)
Raw_App_Options :: struct {
	window:                     Raw_Window_Options,
	application_id, desktop_id: Raw_Str,
	keep_running:               bool,
	on_event:                   proc "c" (data, user: rawptr, kind: u32, urls: [^]Raw_Str, count: uint),
	data, user:                 rawptr,
}
@(private)
call_app_event :: proc "c" (data, _: rawptr, kind: u32, urls: [^]Raw_Str, count: uint) {
	context = handler_context
	list := make([]string, count, context.temp_allocator)
	for i in 0 ..< int(count) {list[i] = string(urls[i].at[:urls[i].len])}
	(cast(proc(_: App_Event, _: []string))data)(App_Event(kind), list)
}
@(private)
raw_app :: proc(w: Window, app: App_Options) -> Raw_App_Options {
	return {
		window = raw_window(w),
		application_id = raw_str(app.application_id),
		desktop_id = raw_str(app.desktop_id),
		keep_running = app.keep_running,
		on_event = call_app_event if app.on_event != nil else nil,
		data = rawptr(app.on_event),
	}
}

// Ends the app, its windows closed.
quit :: proc() {zgx_app_quit()}
// What this thread's heap holds that has been freed goes back to the
// system: a thread that makes what another frees (a socket's reader) calls
// it as it goes quiet.
release_thread_heap :: proc() {zgx_release_thread_heap()}
