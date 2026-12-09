---
section: fixed
---
- **A native tree's menu item is a menu item** (zgx-script `native`, zgx-c, Odin): it was built as a plain column, so choosing one ran its `on_click` but left its menu open, and it had no menu item role, check, radio dot or shortcut. Now it closes its menu as a Rust or script item does (unless `keep_open`) and draws its label with its check and shortcut. Odin's `ui.menu_item(label)` no longer adds `label` as a child, as Luau's `ui.menu_item { "label" }` doesn't.
