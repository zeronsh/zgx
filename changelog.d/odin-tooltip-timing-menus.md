---
section: added
---
- **Odin: tooltip timing and placement, context menu looks, menus opening over their choice**: `ui.tooltip_delay(ms)`, `ui.tooltip_placement(side, align, offset)` and `ui.tooltip_interactive()` (a hover card the pointer can move into), as Luau's; `ui.context_menu_style({...})` styles a context menu's panel (a new style slot, Odin's `SLOT_CONTEXT_MENU`, as hover's), and `ui.context_menu_open(state)` (internal, as Luau's) says whether it shows; `ui.open_over(id)` opens a menu with that item over its trigger, as a select's does.
