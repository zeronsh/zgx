package zgx

// The zgx library, found in the `foreign` collection as
// `foreign:zgx/<platform>/static/` (the default: nothing to install or find
// at run time) or `foreign:zgx/<platform>/shared/` (with
// `-define:ZGX_SHARED=true`, for development and hot reload). opm fills the
// folder from a release; without opm, unpack a release archive (or run
// `bindings/odin/build.sh`) into a folder and pass
// `-collection:foreign=<that folder>`. `-define:ZGX_LIB=<path>` names the
// library file itself instead.
ZGX_SHARED :: #config(ZGX_SHARED, false)

// The platform names opm and the release archives use.
PLATFORM_OS :: "js" when ODIN_OS == .JS else "macos" when ODIN_OS == .Darwin else "windows" when ODIN_OS == .Windows else "freebsd" when ODIN_OS == .FreeBSD else "linux"
PLATFORM_ARCH :: "wasm32" when ODIN_ARCH == .wasm32 else "arm64" when ODIN_ARCH == .arm64 else "amd64"
PLATFORM :: PLATFORM_OS + "-" + PLATFORM_ARCH

// In a browser (`-target:js_wasm32`, `bindings/odin/web`) the library is an
// archive named as an object: Odin gives wasm-ld an object to link, where
// a library's name becomes the module its functions are imported from.
LIB_FILE :: "libzgx_c.o" when ODIN_OS == .JS else "libzgx_c.dylib" when ZGX_SHARED && ODIN_OS == .Darwin else "zgx_c.dll.lib" when ZGX_SHARED && ODIN_OS == .Windows else "libzgx_c.so" when ZGX_SHARED else "zgx_c.lib" when ODIN_OS == .Windows else "libzgx_c.a"
ZGX_LIB :: #config(ZGX_LIB, "foreign:zgx/" + PLATFORM + ("/shared/" when ZGX_SHARED else "/static/") + LIB_FILE)

// Whether the static library links the C++ runtime, as `build.sh` marks
// it: an unoptimized one (`ZGX_C_PROFILE=dev`) links the script engine's
// C++, an optimized one only with video (zgx-c's `video` runs Luau
// compositions); one that calls none never names it. Linux's never does:
// it holds its C++ runtime.
ZGX_CXX :: #config(ZGX_CXX, #exists("foreign:zgx/" + PLATFORM + "/static/links-c++"))
// Linked in its place when it isn't: a library already named.
CXX_LIB :: "system:c++" when ZGX_CXX && ODIN_OS == .Darwin else "system:stdc++" when ZGX_CXX else "system:c"

when !#exists(ZGX_LIB) {
	#panic("zgx: no " + ZGX_LIB + "; put a release's files in a folder and pass -collection:foreign=<folder> (bindings/odin/README.md)")
}

when ODIN_OS == .JS {
	// Linked at the app's own link, never whole: what it calls and what
	// that needs. A warning fails it: a function two of them define with
	// different signatures (compiler_builtins' and Odin's f16 helpers, if
	// both were linked) would trap where it's called.
	@(extra_linker_flags = "--fatal-warnings")
	foreign import lib {ZGX_LIB}
} else when ZGX_SHARED {
	foreign import lib {ZGX_LIB}
} else when ODIN_OS == .Darwin {
	// What the Rust library links (`--print native-static-libs`). Dead
	// stripped: an app links only the zgx it calls (and the areas it
	// enables), not the whole archive.
	@(extra_linker_flags = "-Wl,-dead_strip")
	foreign import lib {
		ZGX_LIB,
		"system:System.framework",
		"system:AppKit.framework",
		"system:AudioToolbox.framework",
		"system:ApplicationServices.framework",
		"system:AVFoundation.framework",
		"system:Carbon.framework",
		"system:CoreAudio.framework",
		"system:CoreFoundation.framework",
		"system:CoreGraphics.framework",
		"system:CoreMedia.framework",
		"system:CoreServices.framework",
		"system:CoreText.framework",
		"system:CoreVideo.framework",
		"system:Foundation.framework",
		"system:IOKit.framework",
		"system:IOSurface.framework",
		"system:Metal.framework",
		"system:QuartzCore.framework",
		"system:Security.framework",
		"system:UserNotifications.framework",
		"system:WebKit.framework",
		"system:objc",
		CXX_LIB,
		"system:iconv",
	}
} else when ODIN_OS == .Windows {
	foreign import lib {
		ZGX_LIB,
		"system:kernel32.lib",
		"system:user32.lib",
		"system:gdi32.lib",
		"system:ole32.lib",
		"system:oleaut32.lib",
		"system:shell32.lib",
		"system:advapi32.lib",
		"system:bcrypt.lib",
		"system:ntdll.lib",
		"system:userenv.lib",
		"system:ws2_32.lib",
		"system:dwmapi.lib",
		"system:uxtheme.lib",
		"system:d3dcompiler.lib",
		"system:dxgi.lib",
		"system:d3d12.lib",
		"system:imm32.lib",
		"system:comctl32.lib",
		"system:propsys.lib",
		"system:windowsapp.lib",
		// The static C and C++ runtime the library is built on, as Odin's
		// own `libcmt`: named, as Odin's linker loads no library an object
		// asks for. An archive's members load only where called.
		"system:libucrt.lib",
		"system:libvcruntime.lib",
		"system:libcpmt.lib",
	}
} else {
	// Sections no one reaches are dropped, as on macOS.
	@(extra_linker_flags = "-Wl,--gc-sections")
	foreign import lib {
		ZGX_LIB,
		// Linking needs libdbus-1's and ALSA's development packages (ALSA
		// for sound); the rest of what zgx uses (X11, Wayland, fonts,
		// Vulkan) it loads as it runs.
		"system:dbus-1",
		"system:asound",
		CXX_LIB,
		"system:gcc_s",
		"system:util",
		"system:rt",
		"system:pthread",
		"system:m",
		"system:dl",
		"system:c",
	}
}

// The interface's layouts (`zgx_script::native`), field for field.
Raw_Node :: struct {
	kind:      u16,
	flags:     u16,
	props:     u32,
	props_len: u32,
	kids:      u32,
	kids_len:  u32,
}
Raw_Prop :: struct {
	prop: u16,
	tag:  u8,
	slot: u8,
	word: u32,
	a:    u64,
	b:    u64,
	c:    u64,
}
Raw_Tree :: struct {
	nodes:     [^]Raw_Node,
	nodes_len: uint,
	props:     [^]Raw_Prop,
	props_len: uint,
	kids:      [^]u32,
	kids_len:  uint,
}
Raw_Layer :: struct {
	axis:      u16,
	option:    u16,
	props:     u32,
	props_len: u32,
	matches:   [4]u32,
}
Raw_Recipe :: struct {
	layers:     [^]Raw_Layer,
	layers_len: uint,
	props:      [^]Raw_Prop,
	props_len:  uint,
	options:    [4]u16,
}
// The sizes zgx asserts of its own (zgx-script's native.rs), on 64-bit
// targets and on wasm32 (a page's), where pointers and `uint`s are half
// as wide.
when size_of(rawptr) == 8 {
	#assert(size_of(Raw_Layer) == 28)
	#assert(size_of(Raw_Recipe) == 40)
	#assert(size_of(Raw_Node) == 20)
	#assert(size_of(Raw_Prop) == 32)
	#assert(size_of(Raw_Tree) == 48)
} else {
	#assert(size_of(rawptr) == 4)
	#assert(size_of(Raw_Layer) == 28)
	#assert(size_of(Raw_Recipe) == 24)
	#assert(size_of(Raw_Node) == 20)
	#assert(size_of(Raw_Prop) == 32)
	#assert(size_of(Raw_Tree) == 24)
}

Raw_View :: distinct rawptr
Raw_Runtime :: distinct rawptr
Raw_App :: distinct rawptr
Raw_Headless :: distinct rawptr
Raw_Window :: struct {
	title:     [^]u8,
	title_len: uint,
	width:     f64,
	height:    f64,
}
Raw_Callback :: #type proc "c" (data: rawptr, user: rawptr)
Raw_Setup :: #type proc "c" (data: rawptr, app: Raw_App)
Raw_Text_Out :: distinct rawptr
Raw_Items_Out :: distinct rawptr
Raw_Build :: #type proc "c" (data: rawptr, user: rawptr) -> Raw_View
Raw_Free :: #type proc "c" (data: rawptr, user: rawptr)
Raw_Filter_Text :: #type proc "c" (data: rawptr, user: rawptr, text: [^]u8, len: uint, out: Raw_Text_Out)
Raw_Filter_Bool :: #type proc "c" (data: rawptr, user: rawptr, value: bool) -> bool
Raw_Filter_Items :: #type proc "c" (data: rawptr, user: rawptr, words: [^]u64, n: uint, out: Raw_Items_Out)
Raw_Filter_Number :: #type proc "c" (data: rawptr, user: rawptr, value: f64) -> f64
Raw_Filter_Handler :: #type proc "c" (data: rawptr, user: rawptr) -> bool
Raw_Submit :: #type proc "c" (data: rawptr, user: rawptr, text: [^]u8, len: uint)

@(default_calling_convention = "c")
foreign lib {
	zgx_abi :: proc() -> u32 ---
	zgx_view_build :: proc(tree: ^Raw_Tree) -> Raw_View ---
	zgx_view_free :: proc(view: Raw_View) ---

	zgx_state_int_new :: proc(runtime: Raw_Runtime, value: i64) -> rawptr ---
	zgx_state_int_get :: proc(state: rawptr) -> i64 ---
	zgx_state_int_set :: proc(state: rawptr, value: i64) ---
	zgx_state_int_release :: proc(state: rawptr) ---
	zgx_state_num_new :: proc(runtime: Raw_Runtime, value: f64) -> rawptr ---
	zgx_state_num_get :: proc(state: rawptr) -> f64 ---
	zgx_state_num_set :: proc(state: rawptr, value: f64) ---
	zgx_state_num_release :: proc(state: rawptr) ---
	zgx_state_f32_new :: proc(runtime: Raw_Runtime, value: f32) -> rawptr ---
	zgx_state_f32_get :: proc(state: rawptr) -> f32 ---
	zgx_state_f32_set :: proc(state: rawptr, value: f32) ---
	zgx_state_f32_release :: proc(state: rawptr) ---
	zgx_state_bool_new :: proc(runtime: Raw_Runtime, value: bool) -> rawptr ---
	zgx_state_bool_get :: proc(state: rawptr) -> bool ---
	zgx_state_bool_set :: proc(state: rawptr, value: bool) ---
	zgx_state_bool_release :: proc(state: rawptr) ---
	zgx_state_str_new :: proc(runtime: Raw_Runtime, text: [^]u8, len: uint) -> rawptr ---
	zgx_state_str_get :: proc(state: rawptr, out: [^]u8, cap: uint) -> uint ---
	zgx_state_str_set :: proc(state: rawptr, text: [^]u8, len: uint) ---
	zgx_state_str_release :: proc(state: rawptr) ---
	zgx_computed_int_new :: proc(runtime: Raw_Runtime, f: proc "c" (data, user: rawptr) -> i64, data, user: rawptr) -> rawptr ---
	zgx_computed_num_new :: proc(runtime: Raw_Runtime, f: proc "c" (data, user: rawptr) -> f64, data, user: rawptr) -> rawptr ---
	zgx_computed_bool_new :: proc(runtime: Raw_Runtime, f: proc "c" (data, user: rawptr) -> bool, data, user: rawptr) -> rawptr ---
	zgx_computed_release :: proc(state: rawptr) ---
	zgx_debounced_int :: proc(runtime: Raw_Runtime, source: rawptr, ms: f64, every: bool) -> rawptr ---
	zgx_debounced_num :: proc(runtime: Raw_Runtime, source: rawptr, ms: f64, every: bool) -> rawptr ---
	zgx_debounced_bool :: proc(runtime: Raw_Runtime, source: rawptr, ms: f64, every: bool) -> rawptr ---
	zgx_debounced_str :: proc(runtime: Raw_Runtime, source: rawptr, ms: f64, every: bool) -> rawptr ---

	zgx_recipe_new :: proc(recipe: ^Raw_Recipe) -> rawptr ---
	zgx_recipe_release :: proc(recipe: rawptr) ---

	zgx_token :: proc(name: [^]u8, len: uint) -> u32 ---
	zgx_theme_declare :: proc(runtime: Raw_Runtime, token: u32, expr: [^]u8, len: uint) -> bool ---
	zgx_theme_load :: proc(runtime: Raw_Runtime, path: [^]u8, len: uint) -> bool ---
	zgx_theme_set :: proc(runtime: Raw_Runtime, name: [^]u8, len: uint) -> bool ---
	zgx_theme_default :: proc(runtime: Raw_Runtime, name: [^]u8, len: uint) -> bool ---
	zgx_theme_register :: proc(runtime: Raw_Runtime, json: [^]u8, len: uint, f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_theme_names :: proc(runtime: Raw_Runtime, f: Raw_Text_Fn, data, user: rawptr) ---
	zgx_theme_current :: proc(runtime: Raw_Runtime, f: Raw_Text_Fn, data, user: rawptr) -> u32 ---
	zgx_theme_follow_system :: proc(runtime: Raw_Runtime, dark: [^]u8, dark_len: uint, light: [^]u8, light_len: uint) ---
	zgx_theme_get :: proc(runtime: Raw_Runtime, token: u32, color: ^u32, number: ^f64, text: Raw_Text_Fn, shadows: proc "c" (data, user: rawptr, at: [^]Shadow, len: uint), data, user: rawptr) -> u32 ---

	zgx_app_run :: proc(window: ^Raw_Window, setup: Raw_Setup, data: rawptr) -> i32 ---
	zgx_app_runtime :: proc(app: Raw_App) -> Raw_Runtime ---
	zgx_app_render :: proc(app: Raw_App, view: Raw_View) ---

	zgx_owner_new :: proc(runtime: Raw_Runtime, name: [^]u8, len: uint) -> u64 ---
	zgx_contribute :: proc(runtime: Raw_Runtime, owner: u64, target: [^]u8, len: uint, place: u32, priority: i32, build: Raw_Build, data, user: rawptr, free: Raw_Free) -> i32 ---
	zgx_filter_text :: proc(runtime: Raw_Runtime, owner: u64, target: [^]u8, len: uint, prop: [^]u8, prop_len: uint, priority: i32, f: Raw_Filter_Text, data, user: rawptr, free: Raw_Free) -> i32 ---
	zgx_filter_bool :: proc(runtime: Raw_Runtime, owner: u64, target: [^]u8, len: uint, prop: [^]u8, prop_len: uint, priority: i32, f: Raw_Filter_Bool, data, user: rawptr, free: Raw_Free) -> i32 ---
	zgx_filter_number :: proc(runtime: Raw_Runtime, owner: u64, target: [^]u8, len: uint, prop: [^]u8, prop_len: uint, priority: i32, f: Raw_Filter_Number, data, user: rawptr, free: Raw_Free) -> i32 ---
	zgx_filter_handler :: proc(runtime: Raw_Runtime, owner: u64, target: [^]u8, len: uint, prop: [^]u8, prop_len: uint, priority: i32, f: Raw_Filter_Handler, data, user: rawptr, free: Raw_Free) -> i32 ---
	zgx_text_out_set :: proc(out: Raw_Text_Out, text: [^]u8, len: uint) ---
	zgx_filter_items :: proc(runtime: Raw_Runtime, owner: u64, target: [^]u8, len: uint, priority: i32, f: Raw_Filter_Items, data, user: rawptr, free: Raw_Free) -> i32 ---
	zgx_items_out_set :: proc(out: Raw_Items_Out, words: [^]u64, n: uint) ---
	zgx_retract :: proc(runtime: Raw_Runtime, owner: u64) -> i32 ---

	zgx_post :: proc(f: Raw_Callback, data, user: rawptr, free: Raw_Free) ---
	zgx_background :: proc(f: Raw_Callback, data, user: rawptr, free: Raw_Free) -> bool ---

	zgx_headless_new :: proc(width: f32, height: f32) -> Raw_Headless ---
	zgx_headless_runtime :: proc(headless: Raw_Headless) -> Raw_Runtime ---
	zgx_headless_mount :: proc(headless: Raw_Headless, view: Raw_View) ---
	zgx_headless_frame :: proc(headless: Raw_Headless) ---
	zgx_headless_wait :: proc(headless: Raw_Headless, ms: f64) ---
	zgx_headless_frames :: proc(headless: Raw_Headless, hz: f64) ---
	zgx_headless_has_text :: proc(headless: Raw_Headless, text: [^]u8, len: uint) -> bool ---
	zgx_headless_click_text :: proc(headless: Raw_Headless, text: [^]u8, len: uint) -> bool ---
	zgx_headless_click_button :: proc(headless: Raw_Headless, text: [^]u8, len: uint, button: u32) -> bool ---
	zgx_headless_hover_text :: proc(headless: Raw_Headless, text: [^]u8, len: uint) -> bool ---
	zgx_headless_wheel_text :: proc(headless: Raw_Headless, text: [^]u8, len: uint, dx, dy: f32) -> bool ---
	zgx_headless_drag_text :: proc(headless: Raw_Headless, from: [^]u8, from_len: uint, to: [^]u8, to_len: uint) -> bool ---
	zgx_headless_drag_out :: proc(headless: Raw_Headless, from: [^]u8, from_len: uint, x, y: f32) -> bool ---
	zgx_headless_bounds :: proc(headless: Raw_Headless, text: [^]u8, len: uint, up: u32, out: ^[4]f32) -> bool ---
	zgx_headless_scrollbar :: proc(headless: Raw_Headless, out: ^[8]f32) -> bool ---
	zgx_headless_system :: proc(headless: Raw_Headless, prefers, held: u32) ---
	zgx_headless_paste :: proc(headless: Raw_Headless) -> bool ---
	zgx_headless_copy :: proc(headless: Raw_Headless, text: [^]u8, len: uint, f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_headless_save_into :: proc(headless: Raw_Headless, dir: Raw_Str) ---
	zgx_headless_download :: proc(f: Raw_Text_Fn, data, user: rawptr) -> rawptr ---
	zgx_headless_sockets :: proc(headless: Raw_Headless, echo: bool) ---
	zgx_headless_key :: proc(headless: Raw_Headless, name: [^]u8, len: uint, held: u32) -> bool ---
	zgx_headless_swipe_text :: proc(headless: Raw_Headless, text: [^]u8, len: uint, forward: bool) -> bool ---
	zgx_headless_semantics :: proc(headless: Raw_Headless, text: [^]u8, len: uint, up: u32, out: ^Raw_Semantics) -> bool ---
	zgx_headless_semantics_ref :: proc(headless: Raw_Headless, r: rawptr, out: ^Raw_Semantics) -> bool ---
	zgx_headless_type :: proc(headless: Raw_Headless, text: [^]u8, len: uint) -> bool ---
	zgx_headless_free :: proc(headless: Raw_Headless) ---

	// The reactive area's (crates/zgx-c/src/reactive.rs).
	zgx_effect_new :: proc(runtime: Raw_Runtime, f: proc "c" (data, user: rawptr), data, user: rawptr) -> rawptr ---
	zgx_effect_release :: proc(effect: rawptr) ---
	zgx_batch :: proc(runtime: Raw_Runtime, f: proc "c" (data, user: rawptr), data, user: rawptr) ---
	zgx_timer_new :: proc(ms: f64, repeat: bool, f: Raw_Tick, data, user: rawptr) -> rawptr ---
	zgx_timer_running :: proc(timer: rawptr) -> bool ---
	zgx_timer_stop :: proc(timer: rawptr) ---
	zgx_use_context :: proc(name: [^]u8, len: uint, out: ^u64) -> bool ---
	zgx_persist_storage :: proc(app_id: [^]u8, app_id_len: uint, dir: [^]u8, dir_len: uint) -> bool ---
	zgx_persist_int :: proc(runtime: Raw_Runtime, key: [^]u8, len: uint, initial: i64) -> rawptr ---
	zgx_persist_num :: proc(runtime: Raw_Runtime, key: [^]u8, len: uint, initial: f64) -> rawptr ---
	zgx_persist_bool :: proc(runtime: Raw_Runtime, key: [^]u8, len: uint, initial: bool) -> rawptr ---
	zgx_persist_str :: proc(runtime: Raw_Runtime, key: [^]u8, len: uint, initial: [^]u8, initial_len: uint) -> rawptr ---
	zgx_persist_save :: proc() ---

	zgx_ref_holds :: proc(r, other: rawptr) -> bool ---
	zgx_ref_editing :: proc(r: rawptr) -> bool ---
	zgx_ref_assistive :: proc(r: rawptr) -> bool ---
	zgx_ref_refresh_ms :: proc(r: rawptr) -> f64 ---
	zgx_ref_pointer :: proc(r: rawptr, out: ^[2]f32) -> bool ---
	zgx_ref_layout_bounds :: proc(r: rawptr, out: ^[4]f32) -> bool ---
	zgx_ref_text_geometry :: proc(r: rawptr) -> u64 ---
	zgx_ref_after_layout :: proc(r: rawptr, f: proc "c" (data, user: rawptr), data, user: rawptr) -> bool ---
	zgx_ref_on_layout :: proc(r: rawptr, f: proc "c" (data, user: rawptr), data, user: rawptr) -> bool ---
	zgx_untracked :: proc(runtime: Raw_Runtime, f: proc "c" (data, user: rawptr), data, user: rawptr) ---
	zgx_settle :: proc(runtime: Raw_Runtime) ---
	zgx_frames_begin :: proc(window_ms: f64, done: proc "c" (data, user: rawptr, frames: ^Raw_Frames), data, user: rawptr) -> rawptr ---
	zgx_frames_finish :: proc(measure: rawptr) ---
	zgx_frames_free :: proc(measure: rawptr) ---
	zgx_now :: proc() -> f64 ---
	zgx_ref_new :: proc(runtime: Raw_Runtime) -> rawptr ---
	zgx_ref_release :: proc(ref: rawptr) ---
	zgx_ref_count :: proc(ref: rawptr) -> u32 ---
	zgx_ref_bounds :: proc(ref: rawptr, out: ^[4]f32) -> bool ---
	zgx_ref_hold_out :: proc(ref: rawptr) -> bool ---
	zgx_ref_focus :: proc(ref: rawptr) -> bool ---
	zgx_ref_blur :: proc(ref: rawptr) ---
	zgx_ref_select_all :: proc(ref: rawptr) -> bool ---
	zgx_ref_scroll_into_view :: proc(ref: rawptr, block: u32, across: u32) -> bool ---
	zgx_ref_scroll_to_row :: proc(ref: rawptr, index: u64, align: u32) -> bool ---
	zgx_ref_lock_pointer :: proc(ref: rawptr) -> bool ---
	zgx_ref_unlock_pointer :: proc(ref: rawptr) ---
	zgx_list_new :: proc(runtime: Raw_Runtime, items: [^]u64, count: uint) -> rawptr ---
	zgx_list_release :: proc(list: rawptr) ---
	zgx_list_len :: proc(list: rawptr) -> u64 ---
	zgx_list_at :: proc(list: rawptr, index: u64, out: ^u64) -> bool ---
	zgx_list_read :: proc(list: rawptr, out: [^]u64, room: u64) -> u64 ---
	zgx_list_index_of :: proc(list: rawptr, word: u64) -> i64 ---
	zgx_ref_selection :: proc(r: rawptr, bytes: bool, out: ^[2]u64) -> bool ---
	zgx_ref_set_selection :: proc(r: rawptr, anchor, focus: u64, bytes: bool) -> bool ---
	zgx_ref_replace_selection :: proc(r: rawptr, text: [^]u8, len: uint) -> bool ---
	zgx_ref_edit :: proc(r: rawptr, edit: u32, extend: bool) -> bool ---
	zgx_ref_history_limits :: proc(r: rawptr, entries, bytes: u64) -> bool ---
	zgx_ref_select_all_text :: proc(r: rawptr) -> bool ---
	zgx_ref_copy :: proc(r: rawptr, cut: bool, f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_ref_range_boxes :: proc(r: rawptr, start, end: u64, bytes: bool, out: [^][4]f32, cap: uint) -> uint ---
	zgx_ref_scroll_info :: proc(r: rawptr, out: ^[2]f32) -> bool ---
	zgx_ref_text_metrics :: proc(r: rawptr, width: f32, out: ^Text_Metrics) -> bool ---
	zgx_ref_snapshot :: proc(r: rawptr, max_width: u32) -> rawptr ---
	zgx_state_int_peek :: proc(state: rawptr) -> i64 ---
	zgx_state_num_peek :: proc(state: rawptr) -> f64 ---
	zgx_state_bool_peek :: proc(state: rawptr) -> bool ---
	zgx_state_str_peek :: proc(state: rawptr, out: [^]u8, cap: uint) -> uint ---
	zgx_state_str_sub :: proc(state: rawptr, from, to: uint, out: [^]u8, cap: uint) -> uint ---
	zgx_state_str_find :: proc(state: rawptr, query: [^]u8, len: uint, match_case: bool, limit: uint, out: [^]u64, cap: uint, more: ^bool) -> uint ---
	zgx_list_push :: proc(list: rawptr, word: u64) ---
	zgx_list_insert :: proc(list: rawptr, index: u64, word: u64) ---
	zgx_list_remove :: proc(list: rawptr, index: u64, out: ^u64) -> bool ---
	zgx_list_set :: proc(list: rawptr, index: u64, word: u64) -> bool ---
	zgx_list_move :: proc(list: rawptr, from: u64, to: u64) ---
	zgx_list_replace :: proc(list: rawptr, items: [^]u64, count: uint) ---

	// The controls area's (crates/zgx-c/src/controls.rs).
	zgx_combo_item :: proc(out: rawptr, value, label, detail: Raw_Str, has_detail: bool) ---
	zgx_drag_export_item :: proc(out: rawptr, kind: u32, bytes: Raw_Str) ---
	zgx_area_containers :: proc() ---
	zgx_scrollbar_style_new :: proc(style: ^Raw_Scrollbar_Style) -> rawptr ---
	zgx_theme_new :: proc(name: [^]u8, len: uint, tokens: [^]Raw_Theme_Token, count: uint, fixed_text_size: bool) -> rawptr ---
	zgx_theme_release :: proc(theme: rawptr) ---
	zgx_scrollbar_style_release :: proc(style: rawptr) ---
	zgx_focus_hold_new :: proc() -> rawptr ---
	zgx_focus_hold_take :: proc(hold: rawptr) ---
	zgx_focus_hold_forget :: proc(hold: rawptr) ---
	zgx_focus_hold_free :: proc(hold: rawptr) ---
	zgx_area_events :: proc() ---
	zgx_copy_answer :: proc(out: rawptr, text, html: Raw_Str, has_html: bool) ---
	zgx_copy_answer_type :: proc(out: rawptr, mime, text: Raw_Str) ---
	zgx_area_controls :: proc() ---
	zgx_area_overlays :: proc() ---
	zgx_area_editing :: proc() ---
	zgx_state_text_new :: proc(runtime: Raw_Runtime, text: [^]u8, len: uint) -> rawptr ---
	zgx_state_text_get :: proc(state: rawptr, out: [^]u8, cap: uint) -> uint ---
	zgx_state_text_set :: proc(state: rawptr, text: [^]u8, len: uint) ---
	zgx_state_text_append :: proc(state: rawptr, text: [^]u8, len: uint) ---
	zgx_state_text_release :: proc(state: rawptr) ---
	zgx_ids_on :: proc() ---
	zgx_tab_label :: proc(out: rawptr, label: Raw_Str, closable: bool) ---
	zgx_select_option :: proc(out: rawptr, value, label: Raw_Str, disabled: bool) ---

	// The platform area's (crates/zgx-c/src/platform.rs).
	zgx_clipboard_read :: proc(f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_clipboard_write :: proc(at: [^]u8, len: uint) -> bool ---
	zgx_clipboard_read_html :: proc(f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_clipboard_read_type :: proc(mime: [^]u8, len: uint, f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_clipboard_write_content :: proc(content: ^Raw_Clipboard, done: proc "c" (data, user: rawptr, ok: bool), data, user: rawptr) -> bool ---
	zgx_clipboard_write_html :: proc(text, html: Raw_Str) -> bool ---
	zgx_clipboard_read_image :: proc(f: proc "c" (data, user: rawptr, bitmap: rawptr), data, user: rawptr) ---
	zgx_clipboard_write_image :: proc(bitmap: rawptr, done: proc "c" (data, user: rawptr, ok: bool), data, user: rawptr) ---
	zgx_open_url :: proc(at: [^]u8, len: uint) -> bool ---
	zgx_badge :: proc(at: [^]u8, len: uint) -> bool ---
	zgx_notify :: proc(title: [^]u8, title_len: uint, body: [^]u8, body_len: uint, tag: [^]u8, tag_len: uint, done: Raw_Notified, data, user: rawptr) ---
	zgx_open_files :: proc(picker: ^Raw_Picker, done: Raw_Paths_Fn, data, user: rawptr) ---
	zgx_save_file :: proc(picker: ^Raw_Picker, done: Raw_Paths_Fn, data, user: rawptr) ---
	zgx_open_folder :: proc(picker: ^Raw_Picker, done: Raw_Paths_Fn, data, user: rawptr) ---
	zgx_read_file :: proc(path: Raw_Str, done: proc "c" (data, user: rawptr, at: [^]u8, len: uint, error: [^]u8, error_len: uint), data, user: rawptr) ---
	zgx_write_file :: proc(path: Raw_Str, bytes: [^]u8, len: uint, append: bool, done: Raw_Text_Fn, data, user: rawptr) ---
	zgx_list_folder :: proc(path: Raw_Str, recursive: bool, done: proc "c" (data, user: rawptr, entries: [^]Raw_Folder_Entry, count: uint, error: [^]u8, error_len: uint), data, user: rawptr) ---
	zgx_keep :: proc(key, value: Raw_Str, forget: bool) -> bool ---
	zgx_kept :: proc(key: Raw_Str, f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_prompt :: proc(window: u64, title, description: Raw_Str, level, buttons: u32, done: proc "c" (data, user: rawptr, answer: u32, at: [^]u8, len: uint), data, user: rawptr) ---
	zgx_fetch :: proc(runtime: Raw_Runtime, request: ^Raw_Request, calls: ^Raw_Fetch_Calls) -> u64 ---
	zgx_fetch_cancel :: proc(id: u64) ---
	zgx_prefers :: proc(runtime: Raw_Runtime) -> u32 ---
	zgx_modifiers :: proc(runtime: Raw_Runtime) -> u32 ---
	zgx_on_open :: proc(f: proc "c" (data, user: rawptr, files: [^]Raw_Str, file_count: uint, urls: [^]Raw_Str, url_count: uint), data, user: rawptr) -> u64 ---
	zgx_on_open_release :: proc(id: u64) -> bool ---
	zgx_open_urls :: proc(urls: [^]Raw_Str, count: uint) ---
	zgx_folder_grant :: proc(path: Raw_Str, f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_folder_resolve :: proc(grant: [^]u8, len: uint, f: proc "c" (data, user: rawptr, path, renewed: Raw_Str, has_renewed: bool), data, user: rawptr) -> bool ---
	zgx_folder_release :: proc(path: Raw_Str) ---
	zgx_socket_open :: proc(runtime: Raw_Runtime, options: ^Raw_Socket_Options, f: proc "c" (data, user: rawptr, kind: u32, at: [^]u8, len: uint), data, user: rawptr, free: proc "c" (data, user: rawptr)) -> rawptr ---
	zgx_socket_state :: proc(socket: rawptr, which: u32) -> rawptr ---
	zgx_socket_send :: proc(socket: rawptr, at: [^]u8, len: uint, binary: bool) -> bool ---
	zgx_socket_close :: proc(socket: rawptr) ---
	zgx_socket_reconnect :: proc(socket: rawptr) ---
	zgx_socket_error :: proc(socket: rawptr, f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_socket_release :: proc(socket: rawptr) ---

	// The overlays area's (crates/zgx-c/src/overlays.rs).
	zgx_toast :: proc(runtime: Raw_Runtime, toast: ^Raw_Toast) -> u64 ---
	zgx_set_tooltip_timing :: proc(timing: ^Tooltip_Timing) ---
	zgx_dismiss_toast :: proc(runtime: Raw_Runtime, id: u64) ---
	zgx_clear_toasts :: proc(runtime: Raw_Runtime) ---
	zgx_toasts_showing :: proc(runtime: Raw_Runtime, f: proc "c" (data, user: rawptr, id: u64, title: [^]u8, len: uint), data, user: rawptr) -> uint ---
	// The components area's (crates/zgx-c/src/components.rs).
	zgx_days_in_month :: proc(year: i32, month: u8) -> u8 ---
	zgx_local_seconds :: proc() -> i64 ---
	zgx_utc_offset :: proc() -> i32 ---
	zgx_is_leap_year :: proc(year: i32) -> bool ---
	zgx_fuzzy_score :: proc(query: [^]u8, query_len: uint, candidate: [^]u8, candidate_len: uint, score: ^i32) -> bool ---
	zgx_editor_step :: proc(r: rawptr, which: u32) -> bool ---
	zgx_editor_scroll_to_line :: proc(r: rawptr, line: u64, align: u32) -> bool ---
	zgx_editor_offset_at :: proc(r: rawptr, x, y: f32, out: ^u64) -> bool ---
	zgx_editor_insert_atom :: proc(r: rawptr, label: [^]u8, label_len: uint, atom: ^Raw_Atom, key: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_editor_atoms :: proc(r: rawptr, f: proc "c" (data, user: rawptr, atoms: [^]Raw_Atom, n: uint), data, user: rawptr) -> bool ---
	// The windows area's (crates/zgx-c/src/windows.rs).
	zgx_window_main :: proc() -> u64 ---
	zgx_window_open_now :: proc(window: u64) -> bool ---
	zgx_window_bool :: proc(window: u64, which: u32) -> rawptr ---
	zgx_window_num :: proc(window: u64, which: u32) -> rawptr ---
	zgx_window_rect :: proc(window: u64, which: u32, out: ^[4]f32) -> bool ---
	zgx_window_transition :: proc(window: u64, duration: ^f64) -> u32 ---
	zgx_window_popups :: proc(window: u64, out: [^]Popup, cap: uint) -> uint ---
	zgx_window_info_get :: proc(window: u64, out: ^Raw_Window_Info) -> bool ---
	zgx_window_last_error :: proc(window: u64, f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_window_displays :: proc(window: u64, f: proc "c" (data, user: rawptr, at: [^]Raw_Display, count: uint), data, user: rawptr) -> bool ---
	zgx_window_hold_frames :: proc(window: u64, ms: f64) ---
	zgx_window_find :: proc(window: u64, op: u32, query: [^]u8, len: uint) -> bool ---
	zgx_window_find_status :: proc(window: u64, out: ^Raw_Find_Status, f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_window_selected_text :: proc(window: u64, html: bool, f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_window_selection :: proc(window: u64, look_up: bool) -> bool ---
	zgx_window_set_flag :: proc(window: u64, which: u32, on: bool) ---
	zgx_window_set_size :: proc(window: u64, which: u32, width, height: f64) ---
	zgx_window_set_bounds :: proc(window: u64, x, y: i32, width, height: u32, placed: bool) ---
	zgx_window_set_title :: proc(window: u64, at: [^]u8, len: uint) ---
	zgx_window_set_glass :: proc(window: u64, glass: u32, plain: bool) ---
	zgx_window_set_appearance :: proc(window: u64, appearance: u32) ---
	zgx_window_set_frame_rate :: proc(window: u64, hz: f64) ---
	zgx_window_do :: proc(window: u64, what: u32) ---
	zgx_window_context_menu :: proc(window: u64, menu: ^Raw_Menu, x, y: f64) -> bool ---
	zgx_window_on_close_request :: proc(f: proc "c" (data, user: rawptr) -> bool, data, user: rawptr, free: proc "c" (data, user: rawptr)) -> bool ---
	zgx_window_on_closed :: proc(f: proc "c" (data, user: rawptr), data, user: rawptr, free: proc "c" (data, user: rawptr)) -> bool ---
	zgx_window_open :: proc(options: ^Raw_Window_Options, build: proc "c" (data, user: rawptr, window: u64) -> Raw_View, data, user: rawptr, free: Raw_Free) -> u64 ---
	zgx_window_declare :: proc(open: rawptr, options: ^Raw_Window_Options, build: proc "c" (data, user: rawptr, window: u64) -> Raw_View, data, user: rawptr, free: Raw_Free) -> u64 ---
	zgx_window_forget :: proc(declared: u64) ---
	zgx_windows_follow :: proc(items: ^Raw_Item_Windows) -> u64 ---
	zgx_on_menu_action :: proc(f: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) ---
	zgx_set_menus :: proc(menus: [^]Raw_Menu, len: uint, error: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_set_menu_state :: proc(action: [^]u8, len: uint, enabled, checked: u32) -> bool ---
	zgx_has_native_app_menu :: proc() -> bool ---
	zgx_command_add :: proc(command: ^Raw_App_Command, run: proc "c" (data, user: rawptr), data, user: rawptr, free: proc "c" (data, user: rawptr)) -> bool ---
	zgx_command_remove :: proc(id: [^]u8, len: uint) -> bool ---
	zgx_command_run :: proc(id: [^]u8, len: uint) -> bool ---
	zgx_shortcut_owner :: proc(keys: [^]u8, len: uint, f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_app_run_with :: proc(options: ^Raw_App_Options, setup: Raw_Setup, data: rawptr) -> i32 ---
	zgx_app_quit :: proc() ---
	zgx_release_thread_heap :: proc() ---
	zgx_issue_report :: proc(runtime: Raw_Runtime, kind: u32, at: [^]u8, len: uint) ---
	zgx_issue_listen :: proc(runtime: Raw_Runtime, f: proc "c" (data, user: rawptr, kind: u32, at: [^]u8, len: uint), data, user: rawptr) -> rawptr ---
	zgx_issue_listener_release :: proc(listener: rawptr) ---
	// The embed area's (crates/zgx-c/src/embed.rs).
	zgx_term_new :: proc(runtime: Raw_Runtime, options: ^Raw_Term_Options) -> rawptr ---
	zgx_term_release :: proc(term: rawptr) ---
	zgx_term_terminal :: proc(term: rawptr) -> rawptr ---
	zgx_term_id :: proc(term: rawptr) -> u64 ---
	zgx_term_on_event :: proc(term: rawptr, f: proc "c" (data, user: rawptr, e: ^Raw_Term_Event), data, user: rawptr, free: proc "c" (data, user: rawptr)) ---
	zgx_term_on_clipboard_read :: proc(term: rawptr, f: proc "c" (data, user: rawptr, request: rawptr), data, user: rawptr, free: proc "c" (data, user: rawptr)) ---
	zgx_term_clipboard_answer :: proc(request: rawptr, allow: bool) ---
	zgx_term_text :: proc(term: rawptr, which: u32, f: Raw_Text_Fn, data, user: rawptr) ---
	zgx_term_num :: proc(term: rawptr, which: u32) -> f64 ---
	zgx_term_status :: proc(term: rawptr, f: proc "c" (data, user: rawptr, s: ^Raw_Program_Status), data, user: rawptr) -> bool ---
	zgx_term_pointer :: proc(term: rawptr, out: ^[2]f32) -> bool ---
	zgx_term_do :: proc(term: rawptr, what: u32) ---
	zgx_term_send :: proc(term: rawptr, how: u32, text: [^]u8, len: uint) ---
	zgx_term_needs_confirm :: proc(term: rawptr) -> bool ---
	zgx_term_snapshot :: proc(term: rawptr, max_width: u32, f: proc "c" (data, user: rawptr, width, height: u32, rgba: [^]u8, n: uint), data, user: rawptr) -> bool ---
	zgx_term_resolve_processes :: proc(f: proc "c" (data, user: rawptr, pid: u32, out: ^Raw_Foreground) -> bool, data, user: rawptr, free: proc "c" (data, user: rawptr)) ---
	zgx_term_processes_pushed :: proc(pushed: bool) ---
	zgx_term_processes_changed :: proc() ---
	zgx_web_new :: proc(runtime: Raw_Runtime, options: ^Raw_Web_Options) -> rawptr ---
	zgx_web_release :: proc(web: rawptr) ---
	zgx_web_view :: proc(web: rawptr) -> rawptr ---
	zgx_web_id :: proc(web: rawptr) -> u64 ---
	zgx_web_on_event :: proc(web: rawptr, f: proc "c" (data, user: rawptr, e: ^Raw_Web_Event), data, user: rawptr, free: proc "c" (data, user: rawptr)) ---
	zgx_web_text :: proc(web: rawptr, which: u32, f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_web_num :: proc(web: rawptr, which: u32) -> f64 ---
	zgx_web_pointer :: proc(web: rawptr, out: ^[2]f32) -> bool ---
	zgx_web_favicon :: proc(web: rawptr, f: proc "c" (data, user: rawptr, width, height: u32, rgba: [^]u8, n: uint), data, user: rawptr) -> bool ---
	zgx_web_do :: proc(web: rawptr, what: u32) -> bool ---
	zgx_web_send :: proc(web: rawptr, how: u32, text, base: Raw_Str) ---
	zgx_web_zoom :: proc(web: rawptr, zoom: f64) ---
	zgx_web_eval :: proc(web: rawptr, js: Raw_Str, f: proc "c" (data, user: rawptr, ok: bool, text: Raw_Str), data, user: rawptr, free: proc "c" (data, user: rawptr)) ---
	zgx_scheme_respond :: proc(answer: rawptr, status: u16, headers: Raw_Str, body: [^]u8, len: uint) ---
	zgx_scheme_fail :: proc(answer: rawptr) ---
	zgx_web_go_to_history :: proc(web: rawptr, n: i32) ---
	zgx_web_history :: proc(web: rawptr, forward: bool, f: proc "c" (data, user: rawptr, url, title: Raw_Str), data, user: rawptr) -> uint ---
	zgx_web_find :: proc(web: rawptr, text: Raw_Str, backwards, case_sensitive: bool, f: proc "c" (data, user: rawptr, ok: bool, text: Raw_Str), data, user: rawptr, free: proc "c" (data, user: rawptr)) ---
	zgx_web_navigation_policy :: proc(web: rawptr, f: proc "c" (data, user: rawptr, url: Raw_Str, main_frame: bool, kind: u32, source: Raw_Str) -> bool, data, user: rawptr, free: proc "c" (data, user: rawptr)) ---
	zgx_web_clear_site_data :: proc(web: rawptr, url: Raw_Str, f: proc "c" (data, user: rawptr, ok: bool, text: Raw_Str), data, user: rawptr, free: proc "c" (data, user: rawptr)) ---
	zgx_web_snapshot :: proc(web: rawptr, full_page: bool, f: proc "c" (data, user: rawptr, ok: bool, width, height: u32, rgba: [^]u8, n: uint), data, user: rawptr, free: proc "c" (data, user: rawptr)) ---
	zgx_web_on_download :: proc(web: rawptr, f: proc "c" (data, user: rawptr, request: rawptr, url, name, mime: Raw_Str), data, user: rawptr, free: proc "c" (data, user: rawptr)) ---
	zgx_web_download_save :: proc(request: rawptr, path: Raw_Str, f: proc "c" (data, user: rawptr, state: u32, received: u64, total: i64, error: Raw_Str), data, user: rawptr, free: proc "c" (data, user: rawptr)) ---
	zgx_web_download_cancel :: proc(request: rawptr) ---
	zgx_session_spawn :: proc(options: ^Raw_Session_Options, size: ^Grid_Size, wake: proc "c" (data, user: rawptr), data, user: rawptr, free: proc "c" (data, user: rawptr), error: Raw_Text_Fn, error_data: rawptr) -> rawptr ---
	zgx_session_release :: proc(session: rawptr) ---
	zgx_session_write :: proc(session: rawptr, bytes: [^]u8, len: uint) ---
	zgx_session_resize :: proc(session: rawptr, size: ^Grid_Size) ---
	zgx_session_size :: proc(session: rawptr, out: ^Grid_Size) ---
	zgx_session_set_palette :: proc(session: rawptr, palette: ^Term_Palette) ---
	zgx_session_events :: proc(session: rawptr, f: proc "c" (data, user: rawptr, e: ^Raw_Session_Event), data, user: rawptr) ---
	zgx_session_answer_clipboard :: proc(session: rawptr, request: rawptr, allow: bool, text: Raw_Str) ---
	zgx_session_num :: proc(session: rawptr, which: u32) -> f64 ---
	zgx_session_screen :: proc(session: rawptr, f: Raw_Text_Fn, data, user: rawptr) ---
	zgx_process_name :: proc(pid: u32, f: Raw_Text_Fn, data, user: rawptr) ---

	// The media area's (crates/zgx-c/src/media.rs).
	zgx_bitmap_alpha :: proc(w, h: u32, alpha: Raw_Alpha, data, user: rawptr) -> rawptr ---
	zgx_bitmap_rgba :: proc(w, h: u32, pixels: [^]u8, len: uint) -> rawptr ---
	zgx_decode_image :: proc(bytes: [^]u8, len: uint, why: Raw_Text_Fn, data, user: rawptr) -> rawptr ---
	zgx_bitmap_size :: proc(bitmap: rawptr, out: ^u32) ---
	zgx_bitmap_pixels :: proc(bitmap: rawptr, out: [^]u8, len: uint) -> bool ---
	zgx_bitmap_release :: proc(bitmap: rawptr) ---
	zgx_image_size :: proc(path: [^]u8, len: uint, out: ^f32, why: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_shader_new :: proc(source: [^]u8, len: uint, fps: f32, layer: bool, why: Raw_Text_Fn, data, user: rawptr) -> rawptr ---
	zgx_shader_release :: proc(shader: rawptr) ---
	zgx_layer_shader_with :: proc(source: [^]u8, len: uint, fps: f32, passes: [^]Shader_Pass, passes_len: uint, images: [^]Shader_Image, images_len: uint, views: [^]Raw_Shader_View, views_len: uint, geometry: [^]u8, geometry_len: uint, why: Raw_Text_Fn, data, user: rawptr) -> rawptr ---
	zgx_fx_new :: proc(name: [^]u8, name_len: uint, preset: [^]u8, preset_len: uint, fields: [^]Raw_Fx_Field, len: uint, why: Raw_Text_Fn, data, user: rawptr) -> rawptr ---
	zgx_fx_fire :: proc(fx: rawptr, x, y: f32) ---
	zgx_fx_info :: proc(fx: rawptr, out: ^Fx_Info) ---
	zgx_fx_source :: proc(fx: rawptr, f: Raw_Text_Fn, data, user: rawptr) ---
	zgx_fx_name :: proc(at: uint, f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_fx_release :: proc(fx: rawptr) ---
	zgx_gpu_view_new :: proc(paint, retire: Raw_Gpu_Frame_Fn, free: Raw_Gpu_Free_Fn, data, user: rawptr) -> rawptr ---
	zgx_gpu_view_release :: proc(view: rawptr) ---
	zgx_gpu_view_invalidate :: proc(view: rawptr) ---
	zgx_gpu_view_animate :: proc(view: rawptr, animating: bool) ---
	zgx_gpu_view_set_opaque :: proc(view: rawptr, opaque: bool) ---
	zgx_gpu_view_backend :: proc(view: rawptr) -> u32 ---
	zgx_gpu_view_of :: proc(view: rawptr) -> rawptr ---
	zgx_path_new :: proc() -> rawptr ---
	zgx_path_release :: proc(path: rawptr) ---
	zgx_path_move :: proc(path: rawptr, x, y: f32) ---
	zgx_path_line :: proc(path: rawptr, x, y: f32) ---
	zgx_path_quad :: proc(path: rawptr, cx, cy, x, y: f32) ---
	zgx_path_cubic :: proc(path: rawptr, ax, ay, bx, by, x, y: f32) ---
	zgx_path_arc :: proc(path: rawptr, cx, cy, r, start, sweep: f32) ---
	zgx_path_rect :: proc(path: rawptr, x, y, w, h, r: f32) ---
	zgx_path_ellipse :: proc(path: rawptr, x, y, w, h: f32) ---
	zgx_path_close :: proc(path: rawptr) ---
	zgx_path_append :: proc(path, other: rawptr) ---
	zgx_path_transform :: proc(path: rawptr, m: ^[6]f32) ---
	zgx_brush_linear :: proc(x1, y1, x2, y2: f32, colors: [^]u32, n: uint) -> rawptr ---
	zgx_brush_radial :: proc(cx, cy, r, ry: f32, colors: [^]u32, n: uint, transform: ^[6]f32) -> rawptr ---
	zgx_brush_conic :: proc(cx, cy, angle: f32, colors: [^]u32, n: uint, transform: ^[6]f32) -> rawptr ---
	zgx_brush_at :: proc(brush: rawptr, offsets: [^]f32, n: uint) -> bool ---
	zgx_brush_release :: proc(brush: rawptr) ---
	zgx_canvas_rect :: proc(drawing: rawptr, x, y, w, h: f32, paint: ^Raw_Paint, radius: f32) ---
	zgx_canvas_circle :: proc(drawing: rawptr, cx, cy, r: f32, paint: ^Raw_Paint) ---
	zgx_canvas_line :: proc(drawing: rawptr, x1, y1, x2, y2: f32, paint: ^Raw_Paint, stroke: ^Raw_Stroke) ---
	zgx_canvas_fill :: proc(drawing: rawptr, path: rawptr, paint: ^Raw_Paint, even_odd: bool) ---
	zgx_canvas_stroke :: proc(drawing: rawptr, path: rawptr, paint: ^Raw_Paint, stroke: ^Raw_Stroke) ---
	zgx_canvas_image :: proc(drawing: rawptr, bitmap: rawptr, path: [^]u8, len: uint, x, y, w, h: f32, fit: u32, radius, opacity: f32) ---
	zgx_canvas_shadow :: proc(drawing: rawptr, path: rawptr, x, y, blur, spread: f32, paint: ^Raw_Paint) ---
	zgx_canvas_clip :: proc(drawing: rawptr, path: rawptr) ---
	zgx_canvas_restore :: proc(drawing: rawptr) ---
	zgx_canvas_text :: proc(drawing: rawptr, text: [^]u8, len: uint, x, y: f32, style: ^Raw_Text_Style) ---
	zgx_canvas_measure_text :: proc(text: [^]u8, len: uint, style: ^Raw_Text_Style, out: ^f32) ---
	zgx_render_canvas :: proc(runtime: Raw_Runtime, render: ^Raw_Render, draw: Raw_Draw, done: Raw_Text_Fn, why: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_render_canvas_bitmap :: proc(runtime: Raw_Runtime, render: ^Raw_Render, draw: Raw_Draw, why: Raw_Text_Fn, data, user: rawptr) -> rawptr ---

	// The text area's (crates/zgx-c/src/text.rs).
	zgx_load_font :: proc(bytes: [^]u8, len: uint, family: Raw_Text_Fn, why: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_replace_font :: proc(bytes: [^]u8, len: uint, family: Raw_Text_Fn, why: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_fade_now :: proc() -> f64 ---
	zgx_number :: proc(n: f64, decimals: i32, flags, sign: u32, currency: [^]u8, currency_len: uint, f: Raw_Text_Fn, data, user: rawptr) ---
	zgx_shortcut_text :: proc(keys: [^]u8, len: uint, f: Raw_Text_Fn, data, user: rawptr) ---
	zgx_i18n_load :: proc(runtime: Raw_Runtime, dir: [^]u8, dir_len: uint, source: [^]u8, source_len: uint, why: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_t :: proc(runtime: Raw_Runtime, key: [^]u8, key_len: uint, args: [^]Raw_Message_Arg, len: uint) -> rawptr ---
	zgx_message_key :: proc(state: rawptr, f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_locale_set :: proc(locale: [^]u8, len: uint) ---
	zgx_locale_get :: proc(tracked: bool, f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_locale_current :: proc(f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_locale_direction :: proc() -> u32 ---
	zgx_locales :: proc(f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_markdown_view_on :: proc() ---
	zgx_markdown :: proc(text: [^]u8, len: uint, flags: u32, f: Raw_Text_Fn, data, user: rawptr) ---
	zgx_markdown_parser_new :: proc(flags: u32) -> rawptr ---
	zgx_markdown_parser_set :: proc(parser: rawptr, text: [^]u8, len: uint, f: Raw_Text_Fn, data, user: rawptr) ---
	zgx_markdown_parser_set_lazy :: proc(parser: rawptr, text: [^]u8, len: uint, threshold: uint, f: Raw_Text_Fn, data, user: rawptr) ---
	zgx_markdown_parser_step :: proc(parser: rawptr, budget: uint, first: i64, f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_markdown_parser_free :: proc(parser: rawptr) ---

	// The anim area's (crates/zgx-c/src/anim.rs).
	zgx_anim :: proc(raw: ^Raw_Anim, why: Raw_Text_Fn, data, user: rawptr) -> rawptr ---
	zgx_spring_to :: proc(state: rawptr, target: f64, params: ^Raw_Spring_To, done: Raw_Callback, data, user: rawptr) -> rawptr ---
	zgx_spring_stop :: proc(run: rawptr) -> f64 ---
	zgx_anime_table_new :: proc() -> rawptr ---
	zgx_anime_table_free :: proc(table: rawptr) ---
	zgx_anime_put :: proc(table: rawptr, key: [^]u8, key_len: uint, value: ^Raw_Anime_Value) ---
	zgx_anime_ready :: proc() -> bool ---
	zgx_animate :: proc(targets: [^]u8, len: uint, params: rawptr, why: Raw_Text_Fn, data, user: rawptr) -> rawptr ---
	zgx_anime_set :: proc(targets: [^]u8, len: uint, props: rawptr, why: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_animation_do :: proc(animation: rawptr, op: u32, arg: f64) -> f64 ---
	zgx_animation_then :: proc(animation: rawptr, f: Raw_Anime_Clip_Fn, data, user: rawptr) ---
	zgx_animation_release :: proc(animation: rawptr) ---
	zgx_anime_animatable :: proc(targets: [^]u8, len: uint, params: rawptr, why: Raw_Text_Fn, data, user: rawptr) -> rawptr ---
	zgx_animatable_to :: proc(animatable: rawptr, name: [^]u8, len: uint, value: ^Raw_Anime_Value, duration: f64, ease: [^]u8, ease_len: uint, why: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_animatable_get :: proc(animatable: rawptr, name: [^]u8, len: uint, num: ^f64, text: Raw_Text_Fn, data, user: rawptr) -> u32 ---
	zgx_animatable_stop :: proc(animatable: rawptr, revert: bool) ---
	zgx_animatable_release :: proc(animatable: rawptr) ---
	zgx_anime_scope :: proc(defaults: rawptr) -> rawptr ---
	zgx_scope_add :: proc(scope: rawptr, f: proc "c" (scope, data, user: rawptr), data, user: rawptr) -> bool ---
	zgx_scope_revert :: proc(scope: rawptr) ---
	zgx_scope_release :: proc(scope: rawptr) ---
	zgx_anime_spring :: proc(bounce, duration: f64, out: [^]f64) ---
	zgx_anime_timeline :: proc(params: rawptr, why: Raw_Text_Fn, data, user: rawptr) -> rawptr ---
	zgx_anime_timer :: proc(params: rawptr, why: Raw_Text_Fn, data, user: rawptr) -> rawptr ---
	zgx_timeline_add :: proc(timeline: rawptr, targets: [^]u8, len: uint, params: rawptr, at: ^Raw_Anime_Value, set: bool, why: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_timeline_call :: proc(timeline: rawptr, f: Raw_Anime_Clip_Fn, data, user: rawptr, at: ^Raw_Anime_Value) -> bool ---
	zgx_timeline_label :: proc(timeline: rawptr, name: [^]u8, len: uint, at: ^Raw_Anime_Value) -> bool ---
	zgx_timeline_sync :: proc(timeline, animation: rawptr, at: ^Raw_Anime_Value) -> bool ---
	zgx_timeline_remove :: proc(timeline: rawptr, targets: [^]u8, len: uint) -> bool ---
	zgx_animation_label :: proc(animation: rawptr, name: [^]u8, len: uint) -> f64 ---
	zgx_anime_engine :: proc(op: u32, arg: f64) -> f64 ---
	zgx_anime_get :: proc(targets: [^]u8, len: uint, property: [^]u8, prop_len: uint, num: ^f64, text: Raw_Text_Fn, data, user: rawptr) -> u32 ---
	zgx_anime_remove :: proc(targets: [^]u8, len: uint) -> bool ---
	zgx_anime_clean :: proc(targets: [^]u8, len: uint, animation: rawptr, props: [^][^]u8, lens: [^]uint, count: uint) -> bool ---
	zgx_anime_draggable :: proc(target: [^]u8, len: uint, params: rawptr, why: Raw_Text_Fn, data, user: rawptr) -> rawptr ---
	zgx_draggable_do :: proc(draggable: rawptr, op: u32, arg: f64) -> f64 ---
	zgx_draggable_release :: proc(draggable: rawptr) ---
	zgx_motion_path_new :: proc(d: [^]u8, len: uint, why: Raw_Text_Fn, data, user: rawptr) -> rawptr ---
	zgx_motion_path_length :: proc(path: rawptr) -> f64 ---
	zgx_motion_path_release :: proc(path: rawptr) ---
	// Sound (crates/zgx-c/src/embed/audio.rs).
	zgx_audio_offline :: proc(runtime: Raw_Runtime, config: ^Audio_Config) -> bool ---
	zgx_audio_render :: proc(out: [^]f32, len: uint) -> bool ---
	zgx_audio_pulled :: proc(runtime: Raw_Runtime, config: ^Audio_Config, wake: proc "c" (data, user: rawptr), data, user: rawptr, free: proc "c" (data, user: rawptr)) -> rawptr ---
	zgx_audio_pull_fill :: proc(pull: rawptr, out: [^]f32, len: uint) -> bool ---
	zgx_audio_pull_release :: proc(pull: rawptr) ---
	zgx_audio_pull_running :: proc(pull: rawptr) -> bool ---
	zgx_audio_pull_set_rate :: proc(pull: rawptr, rate: u32) ---
	zgx_audio_end :: proc() ---
	zgx_audio_update :: proc() ---
	zgx_audio_now :: proc() -> f64 ---
	zgx_audio_prewarm :: proc() ---
	zgx_audio_ui_sounds_enabled :: proc() -> bool ---
	zgx_audio_set_ui_sounds :: proc(enabled: bool) -> bool ---
	zgx_audio_rate :: proc() -> u32 ---
	zgx_audio_block_times :: proc(out: [^]u32, room: uint) -> uint ---
	zgx_audio_stats :: proc(out: ^Audio_Stats) ---
	zgx_audio_device_error :: proc(f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_sound_load :: proc(runtime: Raw_Runtime, path: [^]u8, len: uint, preload: bool) -> rawptr ---
	zgx_sound_load_bytes :: proc(runtime: Raw_Runtime, at: [^]u8, len: uint) -> rawptr ---
	zgx_sound_from_samples :: proc(runtime: Raw_Runtime, samples: [^]f32, len: uint, channels, rate: u32) -> rawptr ---
	zgx_sound_release :: proc(sound: rawptr) ---
	zgx_sound_ready :: proc(sound: rawptr) -> bool ---
	zgx_sound_duration :: proc(sound: rawptr) -> f64 ---
	zgx_sound_format :: proc(sound: rawptr, out: ^[3]u64) -> bool ---
	zgx_sound_error :: proc(sound: rawptr, f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_sound_level :: proc(gain, pitch: f32) -> rawptr ---
	zgx_sound_activate :: proc(sound, level: rawptr) ---
	zgx_audio_play :: proc(sound: rawptr, play: ^Raw_Play) -> rawptr ---
	zgx_audio_music :: proc(path: [^]u8, len: uint, play: ^Raw_Play) -> rawptr ---
	zgx_voice_release :: proc(voice: rawptr) ---
	zgx_voice_playing :: proc(voice: rawptr) -> bool ---
	zgx_voice_id :: proc(voice: rawptr) -> u64 ---
	zgx_voice_at :: proc(voice: rawptr, seconds: f64) ---
	zgx_voice_stop :: proc(voice: rawptr, seconds: f64) ---
	zgx_voice_fade :: proc(voice: rawptr, gain: f32, seconds: f64, curve: Curve) ---
	zgx_voice_set :: proc(voice: rawptr, which: u32, value: f32, state: rawptr) ---
	zgx_voice_send :: proc(voice, bus: rawptr, level: f32, seconds: f64) ---
	zgx_voice_crossfade :: proc(voice, to: rawptr, seconds: f64, gain: f32) ---
	zgx_audio_bus :: proc(name: [^]u8, len: uint) -> rawptr ---
	zgx_audio_add_bus :: proc(name: [^]u8, name_len: uint, parent: [^]u8, parent_len: uint) -> rawptr ---
	zgx_bus_release :: proc(bus: rawptr) ---
	zgx_bus_name :: proc(bus: rawptr, f: Raw_Text_Fn, data, user: rawptr) ---
	zgx_bus_at :: proc(bus: rawptr, seconds: f64) ---
	zgx_bus_set :: proc(bus: rawptr, which: u32, value: f32, state: rawptr) ---
	zgx_bus_fade :: proc(bus: rawptr, gain: f32, seconds: f64, curve: Curve) ---
	zgx_bus_level :: proc(bus: rawptr, out: ^[2]f32) ---
	zgx_bus_add_effect :: proc(bus: rawptr, effect: ^Raw_Effect) -> rawptr ---
	zgx_bus_duck :: proc(bus, side: rawptr, values: ^[4]f32, states: ^[4]rawptr) -> rawptr ---
	zgx_bus_add_custom_effect :: proc(bus: rawptr, effect: ^Raw_Custom_Effect) -> rawptr ---
	zgx_audio_effect_release :: proc(effect: rawptr) ---
	zgx_audio_effect_at :: proc(effect: rawptr, seconds: f64) ---
	zgx_audio_effect_set :: proc(effect: rawptr, name: [^]u8, len: uint, value: f32, state: rawptr) -> bool ---
	zgx_audio_effect_fade :: proc(effect: rawptr, name: [^]u8, len: uint, value: f32, seconds: f64, curve: Curve) -> bool ---
	zgx_audio_effect_remove :: proc(effect: rawptr) ---
	zgx_effect_context_value :: proc(ctx: rawptr, index: uint) -> f32 ---
	zgx_effect_context_value_at :: proc(ctx: rawptr, index, frame: uint) -> f32 ---
	zgx_effect_context_block :: proc(ctx: rawptr, out: ^[3]u64) ---
	zgx_effect_context_side_chain :: proc(ctx: rawptr) -> f32 ---
	zgx_hrtf_set_new :: proc(rate: u32, directions: [^][3]f32, count: uint, left, right: [^]f32, taps: uint, error: Raw_Text_Fn, data, user: rawptr) -> rawptr ---
	zgx_hrtf_set_release :: proc(set: rawptr) ---
	zgx_bus_add_binaural :: proc(bus, set: rawptr, values: ^[2]f32, states: ^[2]rawptr) -> rawptr ---
	zgx_wav_write :: proc(path: [^]u8, path_len: uint, samples: [^]f32, len: uint, channels, rate, encoding: u32, error: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_wav_read :: proc(at: [^]u8, len: uint, f: proc "c" (data, user: rawptr, at: [^]f32, len: uint, channels, rate: u32), error: Raw_Text_Fn, data, user: rawptr) -> bool ---

	// Sound in space (spatial.odin).
	zgx_spatial_place :: proc(e: ^Raw_Emitter, position, velocity: ^[3]f32, l: ^Raw_Listener, out: ^Placement) ---
	zgx_spatial_update :: proc(voice, air: rawptr, e: ^Raw_Emitter, position, velocity: ^[3]f32, l: ^Raw_Listener, until_next: f64, out: ^Placement) -> bool ---
	zgx_spatial_falloff :: proc(f: ^Raw_Falloff, distance: f32) -> f32 ---
	zgx_spatial_cone :: proc(c: ^Cone, facing, to_listener: ^[3]f32) -> f32 ---
	zgx_spatial_air_cutoff :: proc(distance: f32) -> f32 ---
	zgx_spatial_doppler :: proc(emitter, emitter_velocity, listener, listener_velocity: ^[3]f32, factor: f32) -> f32 ---
	zgx_spatial_equal_power :: proc(pan: f32, out: ^[2]f32) ---
	zgx_spatial_vbap :: proc(speakers: [^]f32, azimuth: f32, gains: [^]f32, len: uint) ---
	zgx_spatial_pan :: proc(l: ^Raw_Listener, point: ^[3]f32) -> f32 ---
	// 3D scenes (scene3d.odin): the library's `scene3d` feature.
	zgx_scene_new :: proc() -> rawptr ---
	zgx_scene_release :: proc(scene: rawptr) ---
	zgx_scene_background :: proc(scene: rawptr, rgba: u32, on: bool) ---
	zgx_scene_look :: proc(scene: rawptr, shadows: bool, tone_mapping: u32, exposure: f32, samples: u32) ---
	zgx_scene_exposure :: proc(scene: rawptr, stops: f32) ---
	zgx_scene_set_camera :: proc(scene: rawptr, camera: ^Camera3D) ---
	zgx_scene_camera :: proc(scene: rawptr, out: ^Camera3D) ---
	zgx_camera_matrices :: proc(camera: ^Camera3D, aspect: f32, view, projection: ^matrix[4, 4]f32) ---
	zgx_scene_add :: proc(scene: rawptr, shape: ^Raw_Shape, material: ^Raw_Material, parent: u64, transform: ^Raw_Transform) -> u64 ---
	zgx_scene_add_triangles :: proc(scene: rawptr, triangles: ^Raw_Triangles, material: ^Raw_Material, parent: u64, transform: ^Raw_Transform, error: Raw_Text_Fn, data, user: rawptr) -> u64 ---
	zgx_scene_remove :: proc(scene: rawptr, object: u64) ---
	zgx_scene_set_transform :: proc(scene: rawptr, object: u64, transform: ^Raw_Transform) ---
	zgx_scene_set_material :: proc(scene: rawptr, object: u64, material: ^Raw_Material) ---
	zgx_scene_set_visible :: proc(scene: rawptr, object: u64, visible: bool) ---
	zgx_scene_parent :: proc(scene: rawptr, object: u64) -> u64 ---
	zgx_scene_object :: proc(scene: rawptr, object: u64, transform: ^Raw_Transform, material: ^Raw_Material, visible: ^bool) -> bool ---
	zgx_scene_set_parent :: proc(scene: rawptr, object, parent: u64) ---
	zgx_scene_world_matrix :: proc(scene: rawptr, object: u64, out: ^matrix[4, 4]f32) -> bool ---
	zgx_scene_set_skin :: proc(scene: rawptr, object: u64, joints: [^]Object3D, inverse_binds: [^]matrix[4, 4]f32, len: uint) -> bool ---
	zgx_scene_set_double_sided :: proc(scene: rawptr, object: u64, on: bool) ---
	zgx_scene_set_alpha_cutoff :: proc(scene: rawptr, object: u64, cutoff: f32) ---
	zgx_scene_set_morph_weights :: proc(scene: rawptr, object: u64, weights: [^]f32, len: uint) ---
	zgx_scene_set_transmission :: proc(scene: rawptr, object: u64, t: ^Transmission3D) ---
	zgx_scene_set_clearcoat :: proc(scene: rawptr, object: u64, factor, roughness: f32) ---
	zgx_scene_set_specular :: proc(scene: rawptr, object: u64, factor: f32, color: ^[3]f32, ior: f32) ---
	zgx_scene_transmission :: proc(scene: rawptr, object: u64, out: ^Transmission3D) -> bool ---
	zgx_scene_clearcoat :: proc(scene: rawptr, object: u64, out: ^[2]f32) -> bool ---
	zgx_scene_specular :: proc(scene: rawptr, object: u64, out: ^[5]f32) -> bool ---
	zgx_texture_decode :: proc(at: [^]u8, len: uint, error: Raw_Text_Fn, data, user: rawptr) -> rawptr ---
	zgx_texture_release :: proc(texture: rawptr) ---
	zgx_texture_size :: proc(texture: rawptr, out: ^[2]u32) ---
	zgx_texture_from_pixels :: proc(width, height: u32, pixels: [^]u8, len: uint, error: Raw_Text_Fn, data, user: rawptr) -> rawptr ---
	zgx_scene_set_map :: proc(scene: rawptr, object: u64, map_: u32, texture: rawptr, placement: ^Placement3D) ---
	zgx_scene_map :: proc(scene: rawptr, object: u64, map_: u32, placement: ^Placement3D) -> rawptr ---
	zgx_scene_add_light :: proc(scene: rawptr, light: ^Raw_Light) -> u64 ---
	zgx_scene_set_light :: proc(scene: rawptr, id: u64, light: ^Raw_Light) ---
	zgx_scene_remove_light :: proc(scene: rawptr, id: u64) ---
	zgx_scene_set_light_parent :: proc(scene: rawptr, light, parent: u64) ---
	zgx_scene_set_spot :: proc(scene: rawptr, light: u64, direction: ^[3]f32, inner, outer: f32) ---
	zgx_scene_pick :: proc(scene: rawptr, x, y, width, height: f32, out: ^Raw_Hit) -> bool ---
	zgx_scene_update :: proc() ---
	zgx_environment_studio :: proc() -> rawptr ---
	zgx_environment_load :: proc(path: [^]u8, len: uint) -> rawptr ---
	zgx_environment_from_hdr :: proc(at: [^]u8, len: uint) -> rawptr ---
	zgx_environment_from_equirect :: proc(width, height: u32, rgb: [^]f32, len: uint) -> rawptr ---
	zgx_environment_from_cube :: proc(side: u32, faces: ^[6][^]f32, len: uint) -> rawptr ---
	zgx_environment_ready :: proc(env: rawptr) -> bool ---
	zgx_environment_error :: proc(env: rawptr, f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_environment_release :: proc(env: rawptr) ---
	zgx_scene_set_environment :: proc(scene, env: rawptr, intensity, degrees: f32) ---
	zgx_model_load :: proc(path: [^]u8, len: uint) -> rawptr ---
	zgx_model_from_bytes :: proc(at: [^]u8, len: uint) -> rawptr ---
	zgx_model_ready :: proc(model: rawptr) -> bool ---
	zgx_model_error :: proc(model: rawptr, f: Raw_Text_Fn, data, user: rawptr) -> bool ---
	zgx_model_release :: proc(model: rawptr) ---
	zgx_model_clips :: proc(model: rawptr) -> i64 ---
	zgx_model_clip :: proc(model: rawptr, index: uint, f: Raw_Text_Fn, data, user: rawptr) -> f32 ---
	zgx_model_bounds :: proc(model: rawptr, out: ^[6]f32) -> bool ---
	zgx_scene_add_model :: proc(scene, model: rawptr, parent: u64, transform: ^Raw_Transform, fit: f32) -> u64 ---
	zgx_scene_model_clip :: proc(scene: rawptr, group: u64, name: [^]u8, len: uint, index: i64, seconds: f32) ---
	zgx_scene_model_cameras :: proc(scene: rawptr, group: u64, out: [^]Camera3D, room: uint) -> uint ---
	zgx_scene_model_lights :: proc(scene: rawptr, group: u64, out: [^]Light_Id, room: uint) -> uint ---
	// Videos (crates/zgx-c/src/embed/video.rs, the `video` feature).
	zgx_video_render :: proc(options: ^Raw_Render_Options, progress: proc "c" (data, user: rawptr, done, total: u64) -> bool, error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr, out: ^Raw_Render_Report) -> bool ---
	zgx_video_render_then :: proc(options: ^Raw_Render_Options, progress: proc "c" (data, user: rawptr, done, total: u64) -> bool, done: proc "c" (data, user: rawptr, report: ^Raw_Render_Report), error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) ---
	zgx_video_render_view :: proc(c: ^Raw_Video_Composition, options: ^Raw_Render_Options, build: proc "c" (data, user: rawptr, runtime: Raw_Runtime, clock: ^Raw_Video_Clock) -> Raw_View, progress: proc "c" (data, user: rawptr, done, total: u64) -> bool, error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr, out: ^Raw_Render_Report) -> bool ---
	zgx_video_render_view_then :: proc(c: ^Raw_Video_Composition, options: ^Raw_Render_Options, build: proc "c" (data, user: rawptr, runtime: Raw_Runtime, clock: ^Raw_Video_Clock) -> Raw_View, enter: proc "c" (data, user: rawptr, entering: bool), progress: proc "c" (data, user: rawptr, done, total: u64) -> bool, done: proc "c" (data, user: rawptr, report: ^Raw_Render_Report), error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) ---
	zgx_video_render_still :: proc(options: ^Raw_Render_Options, frame: u64, max_width: u32, error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) -> rawptr ---
	zgx_video_still_pixels :: proc(still: rawptr, size: ^[2]u32, len: ^uint) -> [^]u8 ---
	zgx_video_still_write_png :: proc(still: rawptr, path: Raw_Str, error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) -> bool ---
	zgx_video_still_release :: proc(still: rawptr) ---
	zgx_video_render_still_then :: proc(options: ^Raw_Render_Options, frame: u64, max_width: u32, done: proc "c" (data, user: rawptr, still: rawptr), error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) ---
	zgx_video_still_write_png_then :: proc(still: rawptr, path: Raw_Str, done: proc "c" (data, user: rawptr), error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) ---
	zgx_video_compositions :: proc(script, selected, props: Raw_Str, each: proc "c" (data, user: rawptr, c: ^Raw_Composition_Info), error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) -> bool ---
	zgx_video_stage_new :: proc(options: ^Raw_Video_Stage_Options, build: proc "c" (data, user: rawptr, runtime: Raw_Runtime) -> Raw_View, error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) -> rawptr ---
	zgx_video_stage_frame :: proc(stage: rawptr) -> u64 ---
	zgx_video_stage_time_of :: proc(stage: rawptr, frame: u64) -> f64 ---
	zgx_video_stage_pixel_size :: proc(stage: rawptr, out: ^[2]u32) ---
	zgx_video_stage_step :: proc(stage: rawptr, to: bool, frame: u64, error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) -> bool ---
	zgx_video_stage_settle :: proc(stage: rawptr) ---
	zgx_video_stage_draw :: proc(stage: rawptr, out: [^]u8, len: uint, error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) -> bool ---
	zgx_video_stage_release :: proc(stage: rawptr) ---
	zgx_video_gpu_then :: proc(done: proc "c" (data, user: rawptr), error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) ---
	zgx_video_stage_draw_then :: proc(stage: rawptr, out: [^]u8, len: uint, enter: proc "c" (data, user: rawptr, entering: bool), done: proc "c" (data, user: rawptr), error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) ---
	zgx_video_film_draw_then :: proc(film: rawptr, frame: u64, hold_timeout: f64, out: [^]u8, len: uint, enter: proc "c" (data, user: rawptr, entering: bool), done: proc "c" (data, user: rawptr), error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) ---
	zgx_video_ticks :: proc(fps, file_fps: f64, samples: u32, shutter: f64) -> Video_Ticks ---
	zgx_video_film_new :: proc(c: ^Raw_Video_Composition, options: ^Raw_Render_Options, build: proc "c" (data, user: rawptr, runtime: Raw_Runtime, clock: ^Raw_Video_Clock) -> Raw_View, error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) -> rawptr ---
	zgx_video_film_of_script :: proc(options: ^Raw_Render_Options, error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) -> rawptr ---
	zgx_video_film_frames :: proc(film: rawptr, out: ^Video_Ticks, at: ^u64) -> u64 ---
	zgx_video_film_stage :: proc(film: rawptr) -> rawptr ---
	zgx_video_film_step_to :: proc(film: rawptr, frame: u64, composition: bool, error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) -> bool ---
	zgx_video_film_skips_frames :: proc(film: rawptr) -> bool ---
	zgx_video_film_draw :: proc(film: rawptr, frame: u64, hold_timeout: f64, out: [^]u8, len: uint, error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) -> bool ---
	zgx_video_film_composition :: proc(film: rawptr, f: proc "c" (data, user: rawptr, c: ^Raw_Composition_Info), data, user: rawptr) -> bool ---
	zgx_video_film_tracks :: proc(film: rawptr, f: proc "c" (data, user: rawptr, name: [^]u8, len: uint, from: u64, duration: i64), data, user: rawptr) ---
	zgx_video_film_audio :: proc(film: rawptr, f: proc "c" (data, user: rawptr, clip: ^Raw_Audio_Clip), data, user: rawptr) ---
	zgx_video_film_release :: proc(film: rawptr) ---
	zgx_video_format_named :: proc(name: Raw_Str) -> u32 ---
	zgx_video_format_of_path :: proc(path: Raw_Str) -> u32 ---
	zgx_video_format_is :: proc(format, which: u32) -> bool ---
	zgx_video_ffmpeg :: proc(f: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) -> bool ---
	zgx_video_concat :: proc(parts: [^]Raw_Str, len: uint, output: Raw_Str, format: u32, audio: Raw_Str, error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) -> bool ---
	zgx_video_entry_of :: proc(path: Raw_Str, f: proc "c" (data, user: rawptr, at: [^]u8, len: uint), error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) -> bool ---
	zgx_video_watch_new :: proc(script: Raw_Str, listed: proc "c" (data, user: rawptr), failed, error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr, free: proc "c" (data, user: rawptr)) -> rawptr ---
	zgx_video_watch_compositions :: proc(watch: rawptr, each: proc "c" (data, user: rawptr, c: ^Raw_Composition_Info), data, user: rawptr) -> uint ---
	zgx_video_watch_release :: proc(watch: rawptr) ---
	zgx_video_sink_start :: proc(options: ^Raw_Encode_Options, error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) -> rawptr ---
	zgx_video_sink_push :: proc(sink: rawptr, pixels: [^]u8, len: uint, error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) -> bool ---
	zgx_video_sink_start_then :: proc(options: ^Raw_Encode_Options, done: proc "c" (data, user: rawptr, sink: rawptr), error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) ---
	zgx_video_sink_push_then :: proc(sink: rawptr, pixels: [^]u8, len: uint, done: proc "c" (data, user: rawptr), error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) ---
	zgx_video_sink_finish_then :: proc(sink: rawptr, done: proc "c" (data, user: rawptr), error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) ---
	zgx_video_concat_then :: proc(parts: [^]Raw_Str, len: uint, output: Raw_Str, format: u32, audio: Raw_Str, done: proc "c" (data, user: rawptr), error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) ---
	zgx_video_sink_finish :: proc(sink: rawptr, error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) -> bool ---
	zgx_video_sound_decode :: proc(path: Raw_Str, error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) -> rawptr ---
	zgx_video_sound_new :: proc(samples: [^]f32, len: uint) -> rawptr ---
	zgx_video_sound_samples :: proc(sound: rawptr, len: ^uint) -> [^]f32 ---
	zgx_video_sound_release :: proc(sound: rawptr) ---
	zgx_video_bars :: proc(sound: rawptr, seconds: f64, bars: rawptr, out: [^]f32) ---
	zgx_video_level :: proc(sound: rawptr, seconds: f64, floor_db: f32) -> f32 ---
	zgx_video_waveform :: proc(sound: rawptr, seconds, span: f64, out: [^]f32, count: uint) ---
	zgx_video_mix :: proc(clips: [^]Raw_Audio_Clip, count: uint, fps: f64, frames: u64) -> rawptr ---
	zgx_video_write_wav :: proc(path: Raw_Str, samples: [^]f32, len: uint, error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) -> bool ---
	zgx_video_wav_bytes :: proc(samples: [^]f32, len: uint, f: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) ---
	zgx_video_captions :: proc(text: Raw_Str, f: proc "c" (data, user: rawptr, start, end: f64, at: [^]u8, len: uint), data, user: rawptr) -> uint ---
	zgx_video_ease :: proc(ease: u32, x: f64) -> f64 ---
	zgx_video_interpolate :: proc(x: f64, input, output: [^]f64, count: uint, ease: u32, own: proc "c" (data: rawptr, x: f64) -> f64, data: rawptr, clamp: bool) -> f64 ---
	zgx_video_spring :: proc(frame, fps: f64, spring: ^Raw_Video_Spring) -> f64 ---
	zgx_video_player_new :: proc(runtime: Raw_Runtime, path: Raw_Str, scale: f32, error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) -> rawptr ---
	zgx_video_player_name :: proc(p: rawptr, len: ^uint) -> [^]u8 ---
	zgx_video_player_listen :: proc(p: rawptr, f: proc "c" (data, user: rawptr, event: ^Raw_Player_Event), data, user: rawptr) ---
	zgx_video_player_open :: proc(p: rawptr, id, props: Raw_Str, frame: u64, error: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) -> bool ---
	zgx_video_player_seek :: proc(p: rawptr, frame: u64) ---
	zgx_video_player_set :: proc(p: rawptr, which: u32, on: bool) ---
	zgx_video_player_reload :: proc(p: rawptr) ---
	zgx_video_player_frame :: proc(p: rawptr, playing: ^bool) -> u64 ---
	zgx_video_player_error :: proc(p: rawptr, f: proc "c" (data, user: rawptr, at: [^]u8, len: uint), data, user: rawptr) -> bool ---
	zgx_video_player_composition :: proc(p: rawptr, f: proc "c" (data, user: rawptr, c: ^Raw_Composition_Info), data, user: rawptr) -> bool ---
	zgx_video_player_tracks :: proc(p: rawptr, f: proc "c" (data, user: rawptr, name: [^]u8, len: uint, from: u64, duration: i64), data, user: rawptr) ---
	zgx_video_player_release :: proc(p: rawptr) ---
}
