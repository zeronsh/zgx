---
section: added
---
- **Filters reach a native list's items** (zgx-script, zgx-c, `bindings/odin`): a list in a native tree (Odin's `ui.each`, named by `id` or a class) passes its words through the `items` filters native owners and scripts add at it, as a script's `ui.each` does, and shows rows for what they give back, followed as the list or what the filters read changes. Odin's `ui.filter(owner, "#todos", proc(words: []u64) -> []u64)` (`filter_items`; C's `zgx_filter_items`) filters a native list's words (its items', its keys, or its places) and a script's list's numbers, or else its items' places. Odin's `ui.each` takes `args` for the box its rows lay out in, as `ui.list` does.
