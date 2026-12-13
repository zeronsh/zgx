---
section: added
---
- **An Odin or C paste hears the files on the clipboard** (Odin bindings): `ui.on_paste(proc(e: ui.Paste) -> bool)` is given the clipboard's text and its files (`ui.File`: path, name, size, media type) from a file manager's copy, as Luau's `on_paste` event's `files` are; `ui.clipboard_files()` reads them anywhere (C: `zgx_clipboard_files`). Before, an Odin composer couldn't tell a pasted file from an empty paste.
