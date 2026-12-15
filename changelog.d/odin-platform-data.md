---
section: added
---
- **Odin's platform calls hand back data**, as Luau's closures hold what they need: `notify`, `open_files`, `save_file`, `open_folder`, `prompt`, `on_menu_action`, `on_close_request` and `on_window_closed` take a `data` pointer their handler is given back, so two documents asking at once are told apart.
