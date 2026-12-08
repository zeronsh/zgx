// Containers past column, row and div (`ui.overlay`, `ui.grid`, `ui.scroll`,
// `ui.scroll_x`, `ui.split`, `ui.section`, `ui.separator`), and what shows
// its children as state changes (`ui.show`, `ui.switch`, `ui.each`,
// `ui.presence`, `ui.slot`).
//
// This area's numbers are `generated_containers.odin`'s, its C functions
// `crates/zgx-c/src/containers.rs`'s (declared in a `foreign lib` block here), its
// views `zgx_script::native::areas::containers`'s; what it still lacks of Luau's
// API is `bindings/odin/parity/containers.txt`'s.
package zgx
