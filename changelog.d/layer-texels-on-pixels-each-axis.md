---
section: fixed
---
- **A layer scaled more one way than the other has its texels on pixels along that way** (zgx-gpu): a box under `scale(1.3, 0.7)` rasterizes at the larger scale, which is the device's along x, so its texels now land on device pixels along x as a uniformly scaled layer's do on both axes, rather than a fraction of a pixel off them, which resampled each of its left and right edges over two pixels. Its edges now cover the pixels Chrome's do.
