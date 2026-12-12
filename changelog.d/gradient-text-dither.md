---
section: changed
---
- **Gradient text is dithered as Chrome's is** (zgx-gpu): a linear gradient filling text (`text_gradient`, CSS's `background-clip: text`) is worked out at the device pixels its box touches and dithered in phase with the box's corner, as Chrome draws it into a layer of the box's, rather than taken from an undithered image a texel a point. A radial one keeps that image.
