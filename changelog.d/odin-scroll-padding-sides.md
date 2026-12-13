---
section: added
---
- **Odin and C scroll views keep their padding by side** (Odin bindings): `ui.scroll_padding_sides(top = 44, bottom = 80)` on a scroll view or a list, and `ui.scroll_padding(proc)` follows the sides (or points) a proc gives as the states it reads change, as Luau's `scroll_padding = { top = …, bottom = … }` and its function form do. Before, an Odin app's scroll padding was one number on every side.
