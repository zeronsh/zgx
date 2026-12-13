---
section: changed
---
- **A file drop in C and Odin hears each file's name, size and type**, as Luau's `on_file_drop` does: `zgx_files_fn` takes `zgx_file`s (path, name, size, media type) instead of paths, and Odin's `on_file_drop` a `[]File`. `zgx_headless_drop_files` (Odin's `drop_files`) drops files in tests.
