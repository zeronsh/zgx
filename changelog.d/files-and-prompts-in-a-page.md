---
section: added
---
- **File dialogs and prompts work in a page.** `ui.open_files` opens the browser's file picker and `ui.read_file` reads what was picked; `ui.save_file` opens its save picker where it has one (`showSaveFilePicker`), `ui.write_file` writing the file chosen, else each write downloads the file. Luau's dialogs and file calls were errors in zgx-dom; Odin gains `ui.read_file` and `ui.write_file` (on the disk on the desktop), as `core:os` has no disk in a page. Odin's `ui.prompt` shows a modal dialog in the page (its answer 5, "no native prompt", before). New `Platform::read_file`, `write_file` and `file_size` let a platform keep the files it gives itself.
