---
section: changed
---
- On macOS a text's glyphs keep its place within the pixel by quarters, as Chrome's do, rather than its origin rounding to a whole pixel (in the GPU renderer, the desktop raster and canvas pictures alike); and unwrapped, clamped or ellipsized text measures up to the next 64th of a pixel, as Blink lays it out, so boxes after it (a row of chips) start where Chrome's do.
