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
