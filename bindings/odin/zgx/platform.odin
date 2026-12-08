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
