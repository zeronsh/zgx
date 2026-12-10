---
section: added
---
- **Odin's clipboard and requests do what Luau's do** (zgx-c, `bindings/odin`): `ui.clipboard_write_content` puts text, HTML, types of the app's own and a PNG on the clipboard in one change, `ui.clipboard_read_html`, `ui.clipboard_read_type`, `ui.clipboard_write_html`, `ui.clipboard_read_image` and `ui.clipboard_write_image` match `ui.clipboard.*`, and `on_copy` and `on_selection_copy` can answer with a `Clipboard_Content` carrying types. `ui.fetch` sends a file (`file`) or a form (`multipart`, text and files) as the body, read off the interface's thread. A headless interface's clipboard keeps HTML, types and images, and `ui.copy_selection` puts its copy on it.
