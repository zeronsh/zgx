---
section: fixed
---
- **SVG shapes thinner than a pixel are as light as Chrome draws them** (zgx-gpu): a quarter-pixel line or ring covers in proportion to its width, as Skia's analytic shapes do, rather than a pixel's worth of edge ramp. Chrome parity on macOS, svg_thin_strokes at 1x/1.5x/2x: 0.44/0.21/0.08 to 0.17/0.12/0.04.
