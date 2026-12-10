---
section: fixed
---
- **Colour filters apply in the order given, clamped between** (zgx, the DOM): `.contrast(2.).sepia(1.)` drew as `sepia(1) contrast(2)`, as the layer's shader ran before the contrast whichever came first, and `hue_rotate` then `sepia` composed into one matrix with no clamp between them. The colour-filter shader now runs a chain of up to eight CSS functions, each clamped before the next, a brightness, contrast or saturation set before the first joining it ahead; the DOM writes the chain into `filter` in its order (it wrote no `sepia`, `hue-rotate` or `invert` before).
