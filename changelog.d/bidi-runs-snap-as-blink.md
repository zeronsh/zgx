---
section: fixed
---
- **A line's runs are laid out on Blink's grid** (zgx-text, cosmic-text): on a line of more than one run (a bidi run, a styled span), each run is its shaped width rounded up to the next 64th of a device pixel, as Blink's `LayoutUnit` gives it, with its glyphs at its left. Before, the next run started where the last glyph's advance ended, up to 0.03 px short of Chrome's, and macOS's quarter-pixel glyph positions put words after a run change a quarter of a pixel off. A right-to-left line is as wide as its runs. Against Chrome on a Mac, `text_bidi`'s glyphs are within 0.016 px at 1x and 0.017 px at 2x (before, 0.070 and 0.047). Moving a window to a display of another scale lays its text out again on every platform.
