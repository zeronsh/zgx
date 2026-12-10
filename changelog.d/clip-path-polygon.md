---
section: added
---
- **A polygon clips a view** (zgx, zgx-script, Odin): CSS's `clip-path: polygon()`, its corners lengths or percentages of the box, filled by the nonzero or the even-odd rule, and hit by the same. It is cut by a mask of its exact coverage, as an ellipse is. `ClipShape::Polygon` in Rust, `clip_path = { polygon = { { "50%", 0 }, { "100%", "100%" }, { 0, "100%" } } }` in Luau, `clip_path(ui.Clip_Polygon{points = {...}})` in Odin.
