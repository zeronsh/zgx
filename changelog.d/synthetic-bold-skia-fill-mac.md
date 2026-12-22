---
section: fixed
---
- **Synthetic bold on macOS is filled as Chrome fills it** (zgx-cosmic-text): a synthetic bold glyph's stroked outline is covered by Skia's analytic anti-aliasing (the port Linux's glyphs already use), with none of font smoothing's thickening and no mask gamma, as Chrome fills the path Core Text gives it. zeno's coverage left Geist's 24 px bold "4" with 38 along its bar's top row, Chrome's 64.
