---
section: added
---
- **Odin: list states**: `ui.items_of` holds words in order (an app's ids or indexes), changed in place by `ui.push`, `ui.append_items`, `ui.insert_at`, `ui.remove_at`, `ui.set_key`, `ui.move_item` and `ui.replace_items`, and read (followed) by `ui.count`, `ui.item_at`, `ui.read_items` and `ui.index_of`. `ui.each({items = ids, row = ...})` makes a row per word, keyed by it: a moved word's row keeps its view.
