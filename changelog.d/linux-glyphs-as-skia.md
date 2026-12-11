---
section: changed
---
- **Linux glyph masks are rasterized as Chrome's Skia rasterizes them** (zgx-cosmic-text 0.19.19, zgx-text): a glyph's outline is filled with a port of Skia's analytic anti-aliasing (`SkScan_AAAPath`, its edge builder and blitters), byte for byte what Chrome draws on Linux, in place of zeno's coverage, which differed by a level or more along most edges. Text against headless Chrome on Linux went from 0.55 to 0.26 of 255 a channel at 1x and from 0.32 to 0.13 at 2x. macOS, Windows, Android and the web keep their rasterizers. The port is under Skia's BSD-3-Clause licence (`vendor/cosmic-text/LICENSE-SKIA`).
