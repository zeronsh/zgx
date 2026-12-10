---
section: added
---
- **Odin parity, checked**: `bindings/odin/parity/*.txt` lists every item of Luau's API, every style and the app-facing Rust API with its Odin proc or an exception and its reason (`luau-only:`, `not-for-apps:`, `odin-core:`), and `zgx-c`'s `odin_parity` test fails on anything unlisted or `missing`, so a new Luau or Rust item lands with its Odin proc. zgx-c's native trees take kinds and properties by area (`zgx_script::native::areas`; Odin's `NODE_AREA`), each area with its own Rust module, C header and Odin file.
