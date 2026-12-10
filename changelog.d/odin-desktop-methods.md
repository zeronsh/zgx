---
section: added
---
- **Odin: a window's close hooks, a native context menu, a font in place of another, and a repaint** (`bindings/odin`, zgx-c), as zgx-desktop's `WindowContext` and `WindowHandle` give them:
  - `ui.on_close_request(proc() -> bool)`, called while a window's content is built (its build proc, or `run`'s for the first): asked as the window is asked to close (its close button, `close_window(ask = true)`, the app menu's Quit), false keeping it open. `ui.on_window_closed(proc())` runs as it closes, before its states go.
  - `ui.show_context_menu(entries, x, y)` shows menu entries as a native pop-up menu at a point of the window (macOS), the chosen item going to `on_menu_action`'s handler.
  - `ui.replace_font(bytes)` shapes the families a font holds with it in place of the font they had, in every window.
  - `ui.redraw_window()` repaints all of a window on its next frame.
  - `odin_parity` now lists every zgx-desktop method, each mapped to its Odin proc, field or reason.
