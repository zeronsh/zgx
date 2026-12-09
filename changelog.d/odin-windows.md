---
section: added
---
- **Odin: windows and app menus** (`bindings/odin`, zgx-c `include/zgx_windows.h`):
  - `ui.run(ui.Window{…}, build, ui.App_Options{…})` takes every option a Rust window does (sizes, place, display, title bar, glass, level, tabbing, visibility as a state) and the app's own (application id, keep running, opened URLs and reopen).
  - `ui.open_window`, `ui.window(open, …)` (open while a state is) and `ui.windows({count, keys, options, build, closed})` (one for each item) open more.
  - Each window's states (`window_active`, `window_shown`, `window_full_screen`, `window_maximized`, `window_visible`, `window_zoomable`, `window_zoom`, `window_size`), its title bar area, controls, bounds, popups, full-screen transition, capabilities and displays, and what it does (`set_window_*`, `focus_window`, `drag_window`, `close_window`, `hold_frames`).
  - `ui.command` (the app's commands: menu items with their keys, run from a palette too), `ui.set_menus`, `ui.set_menu_state`, `ui.on_menu_action` and `ui.app_menu_bar`; `ui.host_view` and `ui.native_surface` in a tree.
