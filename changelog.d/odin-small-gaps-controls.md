---
section: added
---
- **Odin controls, commands and drags catch up with Luau's** (Odin bindings, C interface):
  - A form's number field binds a slider, and its text field a segmented control (holding the chosen option's text), as Luau's `field` does; natively a slider takes a number state and a segmented control a text state.
  - A command palette's given commands show their keys as the platform writes them (`⌘N`, `Ctrl+N`) and their id when they have no title.
  - `ui.command`'s `key` may be a text state: the menus rebind as it changes (a shortcut set in the app's settings), as Luau's state or function key does. In C, `zgx_app_command` gains a trailing `key_state`.
  - Every drag handler has a `_data` variant (`on_drag_end`, `on_drag_outside`, `drag_moves_window`, `drop_when`, `on_drag_leave`, `on_drag_spring`, `drag_preview`, `drag_export`, `on_file_drop`), so sources and targets repeated in each window or row tell themselves apart.
