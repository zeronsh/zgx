---
section: added
---
- **Drawing in scripts and Odin matches Rust's** (zgx-script, `bindings/odin`):
  - Paths take another path and a transform: `ui.path():rect(0, 0, 10, 10):append(other):transform({ 1, 0, 0, 1, 10, 0 })`; in Odin `ui.path_append(p, other)` and `ui.path_transform(p, m)`.
  - Gradients place their colors where you say: `offsets = { 0, 0.8, 1 }` on `ui.linear` (which now takes options), `ui.radial` and `ui.conic`; in Odin `offsets = {0, 0.8, 1}` on `ui.linear`, `ui.radial` and `ui.conic`.
  - `bitmap:pixels()` gives a bitmap's straight RGBA as a `buffer`; in Odin `ui.bitmap_pixels(b)`.
  - Odin's `ui.layer_shader_with(source, {passes, images, views, geometry})` makes a layer shader with passes, pictures, GPU views and tagged boxes, as `ui.layer_shader(source, opts)` does in scripts.
  - `odin_parity` lists zgx's drawing modules whole (canvas, svg, image, decoration, glass, GPU views, shader drives) and no longer credits one type's methods to another type with the same name.
