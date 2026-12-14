---
section: added
---
- **Odin's context menus take data**, as Luau's closures hold what they need: `context_menu(items, data)` and `context_menu_span(items, data)` build their items with `context.user_ptr` set to `data`, so rows sharing one menu proc each know which they are; `context_menu` given a proc taking a `Menu_Event` is told where it was asked for, as Luau's is.
