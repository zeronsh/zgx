---
section: added
---
- **`filter` lists** (zgx, zgx-script, Odin): CSS's colour functions in order, each on what the one before made, clamped between as Chrome clamps: `.filter([Filter::Contrast(2.), Filter::Sepia(1.)])` in Rust, `filter = { {"contrast", 2}, {"sepia", 1} }` in Luau (a state or function follows) and `ui.filter({.Contrast, 2}, {.Sepia, 1})` in Odin. Brightness, contrast, grayscale, saturate, sepia, hue-rotate, invert and opacity, eight steps at most, in one layer shader; `hue_rotate`, `sepia` and `invert` now add a step to it, so two of them clamp between as CSS's do.
