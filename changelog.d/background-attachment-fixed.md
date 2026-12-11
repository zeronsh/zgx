---
section: added
---
- **A background layer can lie over the window: `bg_attachment = "fixed"`** (Luau, a `bg_layers` layer's `bg_attachment`, Odin's `bg_attachment` and `Background_Layer.bg_attachment`; Rust's `bg_attachment`, hidden for now): CSS's `background-attachment: fixed`, its tiles laid over the window's box and staying put as the box scrolls under them, cut to the box as any layer. `"scroll"` (the default) lays them over the box; `"local"` reads as it for now. The GPU renderer draws it (the software raster lays it over the box), and the DOM backend writes CSS's `background-attachment`. A gradient runs on from where the window is, and an image's tiles lie on the window's device pixels, as Chrome lays them.
