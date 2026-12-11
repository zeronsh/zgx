---
section: added
---
- **A face turned away can hide its back** (zgx, zgx-script, Odin, zgx-dom): Luau's `backface_visibility = "hidden"` (Odin `ui.backface_visibility("hidden")`) is CSS's `backface-visibility`: while a node's tilt (`rotate_x`, `rotate_y`) turns it to face away, it and its content paint nothing and take no pointer, so two faces back to back make a card that flips. In the browser (zgx-dom) it is CSS's own, and tilts now map there too: `perspective`, `rotate_x` and `rotate_y` become CSS's `perspective()`, `rotateX()` and `rotateY()`, and a skew and a scale come in zgx's order (skew, then scale), as zgx draws them.
