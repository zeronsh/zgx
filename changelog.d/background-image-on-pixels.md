---
section: fixed
---
- **A background image lies on the pixels Blink snaps it to** (zgx-gpu): a box's fitted background picture is placed as Blink places one that doesn't repeat. Along a side it fits in, it is moved in from the box as laid out, and then each edge is rounded to device pixels. Along a side it overflows (`cover`), it lies under the painted box. Before, it was centred in the painted box and left between pixels: at 1.25x, a picture centred in a box 10 points in sat at 335.5 pixels, where Chrome's sits at 335, resampled half a pixel off. A `contain` letterbox at 1x was between pixels too.
