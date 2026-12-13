---
section: fixed
---
- **A picture drawn at several sizes samples its smaller draws as Chrome's GPU does** (zgx-gpu): at cc's level for the draw, blending part of the next past 1/√2 of it, where zgx sampled the nearest level alone. One-pixel stripes drawn at 0.6 of their size no longer show full-contrast beats. Chrome parity on the Mac: images_scaled 0.28 → 0.09 (1x), 1.17 → 0.28 (1.25x), 0.52 → 0.07 (2x); images_smoothing 0.18 → 0.03 at 1.25x.
