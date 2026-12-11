---
section: fixed
---
- **SVG patterns repeat at their own size, radial gradients keep their focal radius, and SVG filters come closer to Chrome's** (zgx-gpu): resvg 0.51 (with tiny-skia 0.12) draws SVG. A pattern whose tile is a fraction of a device pixel (7.5 px) used to repeat at the rounded size (8 px), drifting a pixel every tile; a radial gradient's `fr` was ignored. Chrome parity, svg_patterns: 7.65 → 1.04 mean at 1x; svg_radial 1.37 → 0.09; svg_filters 0.33 → 0.19.
