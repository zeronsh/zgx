---
section: changed
---
- **A rounded box's curve ramps over one device pixel** (zgx-gpu): a curved edge's coverage now falls from the exact edge distance across one device pixel, as Chrome's GPU raster does on every platform, where it fell across the slopes' sum (a pixel and a half on a diagonal, `CALayer`'s ramp), so circles, rounded corners, borders, outlines and shadow rings no longer come out soft beside Chrome. Continuous corners (`corner_curve = "continuous"`) keep `CALayer`'s ramp with its curve.
