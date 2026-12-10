---
section: added
---
- **`grayscale`** (zgx, zgx-script, Odin): CSS's `grayscale()`, 0 to 1, as `.grayscale(x)` in Rust, `grayscale = x` in Luau (a state or function follows) and `ui.grayscale(x)` in Odin. It is `saturate(1 - x)`, within a level of 255 of CSS's own matrix, so it takes no layer and costs nothing a saturate doesn't; one of the two set replaces the other.
