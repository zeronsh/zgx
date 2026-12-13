---
section: fixed
---
- **A context menu is told the keys held as it was asked for**: Rust's `ContextMenuEvent` has `modifiers` (from the secondary click, or the keys of Shift+F10 and the menu key), Luau's `context_menu` function gets `shift`, `ctrl`, `alt`, `meta` and `cmd` as `PointerEvent` always said (they were nil), the web reads them from the browser's `contextmenu` event, and Odin's `Menu_Event` has `held`. The native span menu callback takes the keys after `at`.
