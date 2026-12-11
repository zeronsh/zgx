---
section: added
---
- **Odin item windows follow a list** (Odin bindings, C interface): `ui.windows` takes `items`, a list state, opening a window per word keyed by it, as `ui.each` makes a row per word, and following every change to it, as Luau's `ui.windows` follows its list: a word set in another's place closes its window and opens the new one's. Before, item windows followed only a count, so a list replacing an item kept its old window. In C, `zgx_item_windows` gains a trailing `list`.
