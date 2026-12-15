---
section: fixed
---
- **A transformed box lies on a whole device pixel, as Chrome's does**: where its laid-out place falls between device pixels (a box at x = 10 at 1.25x is at 12.5), it and all it holds land on the nearest whole one before its transform turns, scales or tilts them, as Blink rounds a transformed box's paint offset; its transform's own translation stays as it is. Rotated, scaled and tilted text at 1.25x had sat half a pixel off Chrome's: Chrome parity's transform scenes at 1.25x fall from 1.4–3.6 to 0.3–1.8 in mean difference (transforms_text 3.56 → 1.79, css_transform_origin 1.71 → 0.37, transforms_rotate 1.43 → 0.50), and 1x and 2x are unchanged. Hit tests and damage use the same place.
