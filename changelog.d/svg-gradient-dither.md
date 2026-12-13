---
section: changed
---
- **SVG gradients are dithered as Chrome's are** (zgx-gpu and the software renderer): a linear or radial gradient filling or stroking an SVG path is worked out at each device pixel and has Skia's 8×8 ordered dither added before it rounds, where tiny-skia rounded it undithered. The pattern is in phase with the SVG's own raster (Chrome's is the page's, the same wherever the SVG lies on a multiple of 8 pixels), so an SVG keeps one raster wherever it lies and as it moves.
