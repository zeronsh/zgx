---
section: fixed
---
- **A box's shadow paints only outside the box, as CSS's does** (zgx-gpu, zgx-desktop): a translucent box now shows what lies under it rather than its own shadow, clipped to the rounded box, not its bounding rectangle. Inset shadows, and boxes with continuous corners, are as they were. A large box's shadow is drawn as the bands around its box, so the GPU no longer shades the box's inside for it: 12–27% less GPU time in frames of large shadows (Apple M5 Max).
