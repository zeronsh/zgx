#+build freestanding, js, wasi
package zgx

import "base:runtime"

#assert(size_of(int) == 8 && size_of(rawptr) == 4, "zgx: a plugin is built with -target:wasi_wasm64p32 (or js_wasm64p32): Odin's int as natively, 64 bits")
when ODIN_OS == .WASI {
	#assert(ODIN_VERSION >= "dev-2026-12", "zgx: a plugin needs Odin dev-2026-12 or newer, whose WASI functions on wasi_wasm64p32 are the ones a host links (odin-lang/Odin#8543)")
}

@(private)
guest_build: proc() -> Node

// Makes this module a plugin whose interface `build` makes, shown wherever
// the app that loads it puts it: a plugin's `main` calls this as an app's calls `run`.
plugin :: proc(build: proc() -> Node) {
	handler_context = context
	guest_build = build
}

@(private, export)
zgx_guest_view :: proc "c" (rt: Raw_Runtime) -> Raw_View {
	context = handler_context
	if guest_build == nil {return nil}
	current_runtime = rt
	return take(guest_build())
}

// Room in the plugin's memory for what zgx hands its functions, and what zgx
// gives back for it to keep (`guest_generated.odin` calls them back).
@(private, export)
zgx_guest_alloc :: proc "c" (size, align: u32) -> rawptr {
	context = runtime.default_context()
	p, _ := runtime.mem_alloc(int(size), int(align), kept_allocator())
	return raw_data(p)
}

@(private, export)
zgx_guest_free :: proc "c" (p: rawptr) {
	context = runtime.default_context()
	runtime.mem_free(p, kept_allocator())
}
