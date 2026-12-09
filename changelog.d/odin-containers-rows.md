---
section: added
---
- **Odin: the rest of the containers area**: `ui.contents()`, `ui.confined(child)`, `ui.scrollbar_view(offset, extent)` (a scrollbar drawn apart from its view), `ui.list_ahead(n)` and `ui.virtualize_in_ancestor()` on virtual lists, `ui.scroll_padding(state)` followed, `ui.switch_view(..., keep_focus = true)` and focus holds (`ui.focus_hold`, `ui.take_focus`), and `ui.button_variant(.Primary)` (Luau's button `variant`). Keyed rows over a list state that grew at its end pass only the new keys (`keyed_grown`), and new rows find their place without a scan of every key.
