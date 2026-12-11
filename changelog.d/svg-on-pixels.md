---
section: fixed
---
- **An SVG between device pixels lies on the pixels Blink snaps its box to** (zgx, zgx-gpu): a snapping walk rounds an SVG node's box edges to device pixels, as it does an image's, and its raster is made at that size. Before, a 37-point icon 10 points in at 1.25x was rasterized 47 pixels wide for its 46.25 and drawn resampled, where Chrome draws it on 46. An SVG's raster no longer takes an extra pixel when its size in floats lands a hair over a whole one (24 points at 1.25x, 30.000002 pixels).
