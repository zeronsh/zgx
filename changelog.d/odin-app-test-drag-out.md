---
section: added
---
- **Odin tests drive a running app and a tab torn off** (zgx-c, `bindings/odin`): `bindings/odin/tests/app` is an Odin app run offscreen (macOS's `ZGX_OFFSCREEN`, Xvfb in CI) that opens windows once the app runs, closes a declared window and an item's window as their close buttons do, opens windows under the pointer, and hears a page's and a terminal session's events. Headless, `ui.drag_out(h, text, x, y)` (C: `zgx_headless_drag_out`) lets a drag go outside the interface, over none of the app's windows, the way the desktop host ends one, so a test can tear a tab off.
