---
section: added
---
- **`ui.background` runs an Odin app's work off its thread, on the desktop and in a page** (`zgx_background`): on a thread of its own on the desktop, and at the page's next turn in a browser, which has one thread (Odin's js_wasm32 has no `core:thread`); what it makes comes back by `ui.post`. The notes example's peer uses it, so notes runs in a page; CI's headless Chrome smoke checks that the work ran after `main` returned and posted back.
