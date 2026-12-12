---
section: fixed
---
- **An SVG pattern's tile is drawn at the size Chrome draws it** (zgx-gpu): rounded up to whole device pixels, as Skia rounds it, and a skewed tile no finer than its area. A 7.5-unit tile at 1.5x is drawn at 12 pixels and sampled down, where it was drawn at 11 with its edges half a pixel off. Chrome parity on macOS, svg_patterns at 1x/1.5x/2x: 0.28/0.77/0.21 to 0.28/0.34/0.17.
