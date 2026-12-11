---
section: fixed
---
- **A closed window's states stay readable, and a web view needs no page** (zgx-c, Odin bindings): the states lent for a window (`zgx_window_bool`, `zgx_window_num`; Odin's `ui.window_active(w)`, `ui.window_size(w)` and the rest) were freed as it closed while the app still held them, and came back null for a window that had closed, so a computed value tracking the active window across windows crashed once one closed. They now settle where a closed window is (not active, not shown), follow nothing more, and stay lent until the app ends; a window that has closed or never was gives states of no window. `ui.webview` without `web` dereferenced null; it now makes a page of its own, as Luau's `ui.webview` does, at `src` or showing `html`, closed as it goes.
