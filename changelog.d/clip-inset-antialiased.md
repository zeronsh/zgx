---
section: fixed
---
- **A clip inset's edge between device pixels is antialiased** (zgx): `clip_inset` (Luau's `clip_inset`, Odin's) at a fractional pixel (`clip_inset(0., 0., 6.5, 0.)` at 1x, `clip_inset(0., 0., 3., 0.)` at 1.5x) covers the pixel it crosses partly, as CSS's `clip-path: inset()` does, instead of drawing it whole. Insets on whole pixels cut as before, at no extra cost.
