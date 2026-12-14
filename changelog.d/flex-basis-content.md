---
section: added
---
- **A flex item's basis can be its content** (`flex_basis_content()` in Rust, `basis = "content"` in Luau and Odin, `flex-basis: content` on the DOM): the item starts from its content's size, passing over its `width` (or `height` in a column), as CSS's `flex-basis: content`. A `w(200.)` item holding 50 pt of content starts at 50.
