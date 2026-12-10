---
section: added
---
- **A path clips a view** (zgx, zgx-script, Odin): CSS's `clip-path: path()`, SVG path data (every command, arcs too) in points from the box's corner, filled by the nonzero or the even-odd rule, and hit by the same. It is cut by a mask of its exact coverage, its curves flattened finely enough at the pixel scale. `ClipShape::Path` with `canvas::Path::from_svg` in Rust, `clip_path = { path = "M0 0 H80 L40 40 Z" }` in Luau, `clip_path(ui.Clip_Path{d = "M0 0 H80 L40 40 Z"})` in Odin.
