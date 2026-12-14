---
section: fixed
---
- **On Linux and Windows, synthetic bold is stroked by the share of its size at the device's scale, as Chrome strokes it** (cosmic-text): Blink lays the page out at the device's scale, so Skia strokes a 14 px font at 2x as a 28 px one, by 1/24 of the size at 9 px down to 1/32 at 36. zgx took the share at the size before the scale, as on macOS, and drew bold of a one-weight face 3–4% heavier than Chrome above 1x. Chrome parity's text_synthetic goes from 0.78 to 0.56 at 1.5x and from 0.88 to 0.54 at 2x.
