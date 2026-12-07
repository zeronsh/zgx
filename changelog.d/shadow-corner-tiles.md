---
section: changed
---
- **A box's shadow is its rounded box blurred, as Chrome's is** (zgx-gpu, zgx-desktop): around a rounded corner, and wherever a box is small beside its blur, the shadow now matches Chrome's within a level, where the box's distance alone put several levels too much shadow there. The rectangle's blur is exact (four erfs, one along a side). Each corner's notch, blurred, comes from a small tile in the glyph atlas, made once per corner radius and blur and shared by every box with them. GPU time in frames of large shadows is at or below what it was (Apple M5 Max). Boxes with continuous corners, corners too round for their blur (over about 19 sigmas), and boxes drawn with an image's texture keep the distance's blur.
