---
section: added
---
- **Odin apps run in a browser** (`bindings/odin`): `bindings/odin/build.sh --web` builds zgx-c for a page (wasm32, the script engine's C++ with wasi-sdk), and `bindings/odin/web/build.sh <app> <out>` builds an app with Odin's `-target:js_wasm32`, links the library at the app's own link (`--fatal-warnings`, so a function defined twice with two signatures fails the link), writes wasm-bindgen's glue, and adds the page that loads it (`odin.js`, `odin_env.js`, `zgx.js`). zgx-dom draws the app, as it does a Luau or Rust app there. What a page doesn't do yet is listed in docs/odin.md, "In a browser". The package's long-lived records use `runtime.default_allocator()` (the heap on the desktop, as before; Odin's wasm allocator in a page).
