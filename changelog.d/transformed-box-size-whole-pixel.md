---
section: fixed
---
- **What a transformed box paints lies on whole device pixels of its own space, as Chrome's does**: a rotated, scaled or tilted box and the boxes inside it put their edges on whole device pixels counted from the transformed box's corner, as Blink pixel-snaps what a transformed box paints under its transform, where zgx had drawn them as laid out. A box 30 points tall at 1.25x (37.5 device pixels) paints 38, as Chrome's does; its transform still turns it about its laid-out centre. Chrome parity at 1.25x: 15 of 131 scenes closer to Chrome, none further (transforms_rotate 0.50 → 0.06, perspective_children 0.61 → 0.00, backface_hidden 0.48 → 0.04, transforms_fractional 0.96 → 0.47, transforms_3d 1.42 → 0.99, transforms_text 1.79 → 1.58); 1x and 2x are unchanged.
