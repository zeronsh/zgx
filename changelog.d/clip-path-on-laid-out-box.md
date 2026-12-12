---
section: fixed
---
- A CSS `clip-path` keeps its shape on its box as laid out when the box paints snapped to device pixels, as Chrome clips: at 1.25x a box at 10 points paints from pixel 13, and its circle's centre stays at 62.5, not 63. The mask is rasterized with that fraction in it, its texels still on the device's.
