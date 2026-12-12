---
section: added
---
- **`ui.show_context_menu` opens a menu in a page**, Odin's pop-up menu at a point: zgx-dom's in-page menu, as a secondary click opens a view's `context_menu`, its items' actions sent to `ui.on_menu_action`'s handler (or the command they name) as from a desktop's. It returned false there. Standard items are left out: the browser's own menu has them. CI's headless-Chrome smoke opens one and chooses an item.
