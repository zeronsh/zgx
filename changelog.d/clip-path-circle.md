---
section: added
---
- **A circle clips a view** (zgx, zgx-script, Odin): CSS's `clip-path: circle()`, its radius a length, a percentage or to the nearest or farthest side, its centre anywhere in the box. It cuts the view and what it holds antialiased, as a rounded clip with no layer, and the pointer reaches only what is inside. `.clip_shape(ClipShape::Circle { .. })` in Rust, `clip_path = { circle = "closest_side", at = { "50%", 10 } }` in Luau, `clip_path(ui.Clip_Circle{radius = ui.pct(40)})` in Odin.
