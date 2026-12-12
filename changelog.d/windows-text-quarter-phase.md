---
section: fixed
---
- **Text on Windows keeps its box's place within a pixel, as Chrome's does** (zgx-gpu): a text's origin is no longer rounded to a whole device pixel there; its glyphs take the quarter-pixel place it falls at, as on macOS. At 1.25x, the commonest laptop scale, a box 12.4 CSS pixels in lies 15.5 device pixels in: rounded to 16, every glyph drew half a pixel right of Chrome's, and the parity scenes' text gaps summed 191.7 against 69.9 at 1x.
