---
section: added
---
- **Odin: drag and drop**: `ui.on_drag` (a payload word, or none to leave the press a press), `ui.drag_preview` with `ui.drag_preview_anchor` and `ui.drag_preview_offset`, `ui.on_drag_end`, `ui.on_drag_outside`, `ui.drag_moves_window`; destinations' `ui.drop_when`, `ui.on_drag_over`, `ui.on_drag_leave`, `ui.on_drop` and `ui.on_drag_spring`; and files from other apps, `ui.on_file_drop` and `ui.on_file_hover`. Headless tests drag with `ui.drag_to`.
- **Odin: drags out to other apps**: `ui.drag_export(f)` lists what a drag carries as it leaves the window (`export_text`, `export_url`, `export_file`, `export_image`): Finder, Mail or a browser take it on macOS.
