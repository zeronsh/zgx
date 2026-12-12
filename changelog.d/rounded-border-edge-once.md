---
section: fixed
---
- **A rounded box's background and border meet its edge once, as Chrome paints them**: under a translucent, dashed or dotted border the two are drawn as one group cut by the box's rounded edge, and under an opaque border the background is shrunk by half the border (a sixth of a double's), so none of it shows past the border's edge (Blink's `ComputeBleedAvoidance`). Before, each was cut by the edge in turn, and the background showed through the border's anti-aliased corners: Chrome parity's `paint_bg_border` drops from 76 to 23 at its worst pixel.
