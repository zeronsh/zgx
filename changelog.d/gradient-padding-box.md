---
section: changed
---
- **A linear gradient spans the padding box and repeats under the border, as CSS's does** (zgx-gpu): `bg_gradient` (Luau's `gradient`) on a box with a border stretched over the whole box, border included, where CSS lays it over the padding box (`background-origin: padding-box`) and tiles it out under the border (`background-clip: border-box`). Under an opaque border only the inside changes: the ramp now runs from the border's inner edge, so its ends sit a border's width further in. Under a transparent or translucent border, the border shows the next tile's end, as Chrome draws it. A box with no border looks as it did.
