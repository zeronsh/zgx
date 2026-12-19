---
section: added
---
- **`zgx_fn_resolver`** (zgx-c): a `FN` property whose `a` is `ZGX_FN_RESOLVED` is called through the function a resolver gives for its kind (`"native_Callback"`, `"components_RowFn"`: `zgx_script::native::KINDS`), its `b` and `c` as that function's `data` and `user`. For a host whose functions aren't native pointers: a wasm module's, a VM's. In Odin, `ui.view_for(runtime, build)` makes a view for a runtime such a host gives, and `ui.raw_runtime()` is the runtime the interface runs in, for C functions that take one.
- **The Odin bindings build for wasm** (`wasm32`, `wasm64p32`): zgx's functions are the module's imports (module `"zgx"`), and what outlives a call is kept in its memory.
- **`zgx_ref_selector`** (zgx-c): the class that selects a ref's elements, as `ui.animate` takes them, written by zgx rather than worked out from the ref's address.
- **`ui.switch_view` by text calls its chooser with the text** (zgx-script, `CaseTextFn`): lent to the call, not an index.
