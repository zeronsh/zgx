---
section: changed
---
- **A mask image drawn larger than its pixels is filtered** (zgx-gpu): a `Scene::set_mask` image (and CSS `mask-image`) stretched over its box now ramps between its texels (bilinear, clamped at its edges), as Chrome draws a mask image, instead of showing each texel as a block. Nothing shows past the image's edges, as before. Chrome parity's masks_image falls from 5.36 / 5.79 / 5.74 (1x / 1.25x / 2x) to 0.01 / 0.16 / 0.09, under Chrome's own floor.
