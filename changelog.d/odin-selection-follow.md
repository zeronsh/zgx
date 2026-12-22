---
section: added
---
- **Odin and C selection colours follow a state** (Odin bindings): `ui.selection_color(s)` and `ui.selected_text_color(s)` take an `Int` state holding `0xRRGGBBAA` (below 0, the theme's), as Luau's `selection_color = state` does. Before, an Odin app's selection colours were fixed or a theme token.
