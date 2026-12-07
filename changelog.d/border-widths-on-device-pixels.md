---
section: changed
---
- **Border widths lay out and paint on whole device pixels, as Chrome's do** (zgx, zgx-gpu, zgx-desktop): with a window's pixel scale set, a non-zero border under one device pixel is one, and any other is floored to whole ones (1.5 is 1 at 1x, 3 device pixels at 2x). What the box holds moves in by the rounded width. A half-pixel border at 1x was a half-strength line; it is now one pixel of its colour. Without a pixel scale (headless scenes) widths stay exact. The scene rounds them as a box's style is given, as a browser's computed style does, so with a pixel scale set a node's kind (`Scene::kind`) reads its border widths rounded, and the inspector's box overlay shows them so; changing the pixel scale rounds again from the widths given.
