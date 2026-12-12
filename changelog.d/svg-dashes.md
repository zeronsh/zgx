---
section: fixed
---
- **An SVG stroke's dashes fall where Chrome's do** (zgx-gpu): a dashed path is dashed as Skia's dash path effect dashes it, measuring a circle's quarter turns as the conics Chrome draws, then stroked as Chrome's GPU raster strokes it. Chrome parity's svg_dashes on macOS: 0.90, 0.12 and 0.13 to 0.02, 0.01 and 0.01 mean at 1x, 1.5x and 2x.
