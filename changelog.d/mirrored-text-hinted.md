---
section: fixed
---
- Text in device space (a window's turned or unevenly scaled text, a canvas's mapped text) keeps its upright glyphs' rows wherever the map keeps lines level, as Skia does on Linux: a mirror draws its hinted glyphs flipped, and a shear across keeps them hinted in y with their baselines on whole pixels. Unhinted, both came out a row lower than upright text on Linux.
