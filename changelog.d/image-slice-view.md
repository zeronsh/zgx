---
section: fixed
---
- **A view's `image_slice` (Luau's and Odin's `slice`) draws in nine pieces.** It reached only the view's own node, while the picture is drawn by a node inside it, so the image was drawn whole, stretched: a frame's corners grew with its box. The picture's node now takes the slice and covers the box whatever its fit, as CSS's `border-image` does. Luau's pictures wrapped for a host surface or a fallback take it as they take `fit`.
