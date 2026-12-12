---
section: fixed
---
- **Synthetic bold stays bold under a transform** (zgx-text, zgx-cosmic-text): a turned or unevenly scaled text in a face without a bold, drawn in device space, is stroked in the glyph's own space before the matrix takes it, as Skia strokes it. It was drawn at the regular weight, by Core Text on macOS and by swash elsewhere. A quarter turn of a 16 px "l" is now as heavy as the upright bold one, 8.9 device pixels of ink more than its regular, where it had none.
