---
section: changed
---
- **On macOS, text's glyphs are drawn by Core Text, as AppKit and Chrome draw them** (zgx-text): every face but colour ones now rasterizes through Core Graphics instead of swash. Their outlines cover the same area, but at small sizes Core Graphics spreads coverage differently (a stem's top row whole where swash's was half), so a 12 px line of Geist had 5% less ink than AppKit's and Chrome's, which match each other. Text against Chrome at 1x went from 0.48–2.26 mean difference to 0.00–0.13. A glyph costs about 2 µs more to draw the first time it is cached, and its bitmap, cropped to its ink, is no larger. Other platforms are unchanged.
