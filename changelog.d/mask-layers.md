---
section: added
---
- **A view can show through several masks composited over each other** (zgx, zgx-script, zgx-dom, Odin): CSS's comma-separated `mask` with `mask-composite` (add, subtract, intersect, exclude), each layer an image or a gradient with its own size, position, tiling and mode: `.mask_layers([MaskLayer { .. }])` in Rust, `mask_layers = { { radial = … }, { gradient = …, composite = "subtract" } }` in Luau, `mask_layers(…)` in Odin, and CSS's own lists in the browser.
