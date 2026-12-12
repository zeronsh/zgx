---
section: changed
---
- **Rounded shapes drawn on the CPU are covered by their area** (zgx-gpu): a canvas's rounded boxes, rings and ovals (and the borders drawn with them: double, groove, ridge, inset, outset, and conic-painted ones) cover each edge pixel by the shape's exact area over it, as Chrome's GPU raster covers them, rather than on 4×4 samples that put an edge on a quarter pixel. Straight-edged paths, dashes and dots stay sampled, as Chrome's path renderer samples them. Their edges move by up to a few levels.
