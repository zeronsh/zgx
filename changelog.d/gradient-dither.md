---
section: changed
---
- **Gradients are dithered as Chrome's are** (every renderer but the DOM's): linear, radial and conic gradients, on the GPU and in rasters, add Skia's 8×8 ordered dither to each pixel's colour before it rounds, in phase with Chrome's pattern, where every other pixel of a gradient sat a level off Chrome's. A gradient along one axis with two or three stops is worked out per pixel by a built-in fill rather than read from an 8-bit ramp; more stops, or a box with inset shadows, keep the ramp, undithered. Canvas gradients are computed per pixel in floating point rather than by tiny-skia's.
