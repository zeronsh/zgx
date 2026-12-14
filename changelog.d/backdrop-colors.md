---
section: added
---
- **Backdrop colour filters** (zgx, zgx-gpu, the raster, the DOM): `.backdrop_colors(&[..])` adds CSS `backdrop-filter`'s colour functions after its blur (brightness, contrast, grayscale, saturate, sepia, hue-rotate, invert), each function's colours clamped before the next as CSS clamps them, in as few colour maps as that allows. Against Chrome, panes filtered by colours alone match to the level (mean 0.07, from 48.7 with no filter), and a glass pane's `blur(8px) saturate(1.8)` takes the blur's own difference. Blurs without colours draw with a shader that leaves the colour code out, at the GPU time they took.
