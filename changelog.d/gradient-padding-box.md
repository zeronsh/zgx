---
section: changed
---
- **A linear gradient spans the padding box and repeats under the border, as CSS's does** (styles: Rust's `bg_gradient`, Luau's `gradient`, Odin's `gradient`): on a box with a border it stretched over the whole box, border included, where CSS lays it over the padding box (`background-origin: padding-box`) and tiles it out under the border (`background-clip: border-box`). Under an opaque border the ramp now runs from the border's inner edge; under a transparent or translucent one the border shows the next tile's end, as Chrome draws it. Such a box is rasterized (as a gradient at any other angle is) rather than drawn as a ramp. A box with no border looks and draws as it did. A scene's own `Background::Linear` keeps spanning the whole box.
