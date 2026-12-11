---
section: added
---
- **C and Odin apps' library builds for the browser** (zgx-c, zgx-dom): `zgx-c` now builds for `wasm32-unknown-unknown`, every `zgx_*` function there with its desktop signature, and an app's `zgx_app_run` and `zgx_app_render` run on zgx-dom, its views the page's DOM. The page is the app's one window (its title the document's, its size the viewport's); `zgx_fetch` goes through the page's `fetch`, as Luau's `ui.fetch` does there. What a browser can't do yet answers as Luau's does on the web: other windows, menus and native prompts do nothing, terminal sessions don't start, sockets fail to connect, and canvas pictures and decoded images are refused with an error.
