---
section: fixed
---
- **Slash stripes are antialiased over one device pixel at every scale** (zgx-gpu): a `Brush::Slash` (`bg_fill`, a canvas fill or stroke) is worked out at each device pixel as a gradient repeating along the diagonal, each pixel the part of it the stripes cover. It was a tile of logical pixels, hard-edged at 1x and blurred over several device pixels when scaled up. Against Chrome's page of the same stripes drawn as polygons (the new `paint_slash` scene), the mean difference fell from 10.45 to 0.05 at 1x, 12.12 to 1.71 at 1.25x and 11.11 to 0.02 at 2x (of 255), as zgx-dom draws them; what is left at 1.25x is Chrome's raster sampling the polygons' edges four times a pixel. Rasterizing stripes takes about half the time it did.
- `chrome_parity` has two more scenes, so both renderers are measured on them from now on: `paint_linear_points` (linear brushes between two points of the box, some past its edges, against SVG gradients in user space) and `paint_slash`.
