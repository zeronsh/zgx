---
section: fixed
---
- **A drawn glass's corners follow what its style reads** (where the system has no glass of its own: before macOS 26, Windows, Linux, the web): `ui.glass { radius = state }` or `corners = function() … end` now rounds as the state changes, as its tint already did; before, the corners kept their first value. Odin and C glass and SVG tints also follow an `Int` state (`ui.tint(s)`), and a glass's corners a proc (`ui.glass_corners(proc)`), as Luau's `tint` and `corners` do.
