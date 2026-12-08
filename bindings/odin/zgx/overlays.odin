// What shows above the window's content: `ui.modal`, `ui.popover`,
// `ui.menu`, `ui.menu_item`, `ui.submenu`, context menus, `ui.layer`, toasts.
//
// This area's numbers are `generated_overlays.odin`'s, its C functions
// `crates/zgx-c/src/overlays.rs`'s (declared in a `foreign lib` block here), its
// views `zgx_script::native::areas::overlays`'s; what it still lacks of Luau's
// API is `bindings/odin/parity/overlays.txt`'s.
package zgx
