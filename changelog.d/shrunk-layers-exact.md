---
section: fixed
---
- **A view shown smaller is as sharp as Chrome draws it** (zgx-gpu): a layer scaled below 1 (`scale`, `transform`, or inside something scaled), held still, now rasterizes at the scale it shows at with its texels on the window's pixels, as a magnified one already did, instead of at the √2 step nearest and resampled (soft by up to a sixth). While its scale moves it keeps to steps, drawn once per step it crosses, and is drawn once more at its scale when it stops.
