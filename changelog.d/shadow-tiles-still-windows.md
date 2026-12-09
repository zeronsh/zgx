---
section: fixed
---
- **Every shadow in a still window is its box blurred from the first frame** (zgx-gpu): before, a window whose first frame wanted more than a quarter of the atlas in corner tiles drew the rest with the distance's blur, and kept them that way until something redrew them. Chrome's pill shadow in the parity scenes was up to 3 levels lighter around its ends.
  - Only shadows whose tile changes frame after frame (an animated blur or radius) share the quarter of the atlas per run of frames. A shadow wanting its first tile may take up to half the atlas in a frame.
  - Corner tiles count as a cache that can be remade: an atlas they fill starts over rather than grows.
