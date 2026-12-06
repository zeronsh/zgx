---
section: changed
---
- **Text on Linux advances in whole device pixels, as Chrome's does** (zgx-text, zgx-gpu, zgx-desktop): each glyph's own advance is rounded at its size times the window's scale, kerning added, and the sum rounded again, so glyphs, text widths and wrap points match Chrome there. Text measured on Linux can be up to a pixel or so wider or narrower per word than before; each window lays out at its own scale, and one moved to an output of another scale lays its text out again. A terminal's cell grid keeps its exact metrics. macOS, Windows and the browser are unchanged.
