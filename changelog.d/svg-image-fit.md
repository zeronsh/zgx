---
section: changed
---
- **An SVG fits its box by its own `preserveAspectRatio`, as an `<img>` does** (zgx-gpu): the `svg` view's box is the document's viewport, so its `viewBox` fits the box whole and centred by default as before, and `none` now stretches it, `slice` fills and crops, and `xMinYMin` and the rest align it; a document with a size but no `viewBox` stretches to the box, as Blink draws it. It used to be fitted whole and centred whatever it asked for. Chrome parity, svg_image_fit: 15.29 → 0.18 mean at 1x, 15.29 → 0.08 at 2x.
