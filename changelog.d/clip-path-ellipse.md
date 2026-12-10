---
section: added
---
- **An ellipse clips a view** (zgx, zgx-script, Odin): CSS's `clip-path: ellipse()`, its radii lengths, percentages of the box's width and height, or to the nearest or farthest side. It is cut by a mask of its exact coverage, made at device pixels at a flush and again only as the box or the scale changes, and multiplied with any mask the view has. `ClipShape::Ellipse` in Rust, `clip_path = { ellipse = { "50%", 20 } }` in Luau, `clip_path(ui.Clip_Ellipse{rx = ui.pct(50), ry = 20})` in Odin.
