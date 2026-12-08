---
section: added
---
- **Text input and posting from any thread, in C and Odin** (zgx-c, zgx-desktop, zgx-script): ABI 6 adds `ui.input` and `ui.textarea` to the Odin bindings (kind 6 in C), zgx's own editor bound to a new text state (`ui.state("")`, `zgx_state_str_*`), with a placeholder, a label and `ui.on_submit(proc(text))`. `zgx_post(f, data, user, free)` (`ui.post` in Odin) runs a function on the app's thread from any thread, in order, freeing its data exactly once, run or not; nothing runs or wakes while nothing is posted. Luau's `ui.input` and `ui.textarea` take the same `on_submit = function(text)`: Enter in a one-line input, ⌘Enter (Ctrl+Enter on Windows and Linux) in a textarea. `bindings/odin/examples/notes` shows both.
