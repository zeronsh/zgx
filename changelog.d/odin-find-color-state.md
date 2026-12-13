---
section: added
---
- **An Odin find match's colour follows a state** (Odin bindings): `ui.find_matches(query, color = s, current_color = c)` takes an `Int` state holding `0xRRGGBBAA` (below 0, the theme's), as Luau's `find = { color = state }` does. Before, Odin's find colours were fixed or a theme token.
