---
section: added
---
- **A clip shape's lengths can be of its padding, content or margin box** (zgx, zgx-script, Odin): CSS's `clip-path` reference box, `circle(closest-side) content-box` and the like: `.clip_shape_box(ShapeBox::Content)` in Rust, `clip_path = { circle = true, box = "content_box" }` in Luau, `Clip_Circle{box = .Content_Box}` in Odin. Hit tests follow the shape so placed.
