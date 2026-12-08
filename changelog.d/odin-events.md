---
section: added
---
- **Odin: events**: `ui.on_key`, `ui.on_key_up`, `ui.on_press`, `ui.on_release`, `ui.on_pointer_move`, `ui.on_hover`, `ui.on_focus`, `ui.on_blur`, `ui.on_wheel`, `ui.on_pinch`, `ui.on_double_click`, `ui.on_aux_click`, `ui.on_resize` and `ui.on_mount`, each given a `ui.Event` (key and code, keys held, points in the window's and its own space, deltas, scale, size, clicks, button) and returning whether it took the event; and `ui.capture_keys`, `ui.focusable`, `ui.focus_on_press`, `ui.pointer_events`, `ui.window_drag`. A node's handlers share one listener, as a script's do. zgx-c's `zgx_event` and `zgx_event_fn` (`include/zgx_events.h`).
- **Odin: back and forward**: `ui.on_navigate(f)` hears a step back or forward made over an element (on macOS, a trackpad's swipe between pages where nothing under the fingers scrolls that way); the nearest with it takes it. Headless tests swipe with `ui.swipe(h, text, forward)`.
