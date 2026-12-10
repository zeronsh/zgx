---
section: added
---
- **An inset clips a view with corners of its own** (zgx, zgx-script, Odin): CSS's `clip-path: inset(… round …)`, the box inset and each corner rounded by its own radius, drawn in where they'd overlap, cut antialiased as a rounded clip with no layer: `ClipShape::Inset { inset, radii }` in Rust, `clip_path = { inset = 8, round = 12 }` in Luau, `clip_path(Clip_Inset{…})` in Odin.
