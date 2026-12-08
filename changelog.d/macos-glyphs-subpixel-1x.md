---
section: changed
---
- **Text on a 1x screen keeps its glyphs' places within the pixel on macOS** (zgx-gpu): below 2x, macOS text no longer puts each glyph on a whole device pixel, and each glyph keeps its quarter-pixel place as at 2x. AppKit's own text keeps them within the pixel (by thirds of a pixel), as does Chrome's (by quarters). Against Chrome at 1x, body text's mean difference falls from 3.33 to 0.85. Windows and Linux keep whole-pixel glyphs below 2x. A line that only moves on macOS may now shade its glyphs differently as its start passes each quarter pixel, as AppKit's does.
