---
section: fixed
---
- **An SVG at a size that isn't whole device pixels covers the pixels its edges round to** (zgx-gpu): an untransformed SVG's edges snap as Chrome's do and its raster is that many pixels, drawn a texel a pixel; a 37-point icon at 1.5x was a 56-pixel raster squeezed into 55.5 and showed half of its last column.
