---
section: fixed
---
- **Text on Windows keeps its box's place within a pixel, as Chrome's does** (zgx-gpu): a text's origin is no longer rounded to a whole device pixel there; each glyph takes the quarter-pixel place it falls at, as on macOS and Linux. At 1.25x, the commonest laptop scale, a box 12.4 CSS pixels in lies 15.5 device pixels in; rounded to 16, every glyph drew half a pixel right of Chrome's. The parity scenes' summed gap at 1.25x falls from 191.6 to 86.6.
