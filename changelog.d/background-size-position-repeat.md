---
section: added
---
- **Background tiles are sized, placed and repeated as CSS's: `bg_size`, `bg_position` and `bg_repeat`** (Luau, Odin; Rust's `bg_size`/`bg_position`/`bg_repeat`, hidden for now, each with a `parse` of CSS's syntax), for a `gradient` and a `bg_image`: `bg_size = "40px 20px"`, `bg_position = "right 10px bottom"`, `bg_repeat = "space"` (and `"round"`, `"repeat-x"`, two values). A gradient takes CSS's defaults for the rest (its origin box, top left, repeated); an image keeps what `bg_image` gives it (sized as `bg_fit` says, centred, once). `bg_clip` and `bg_origin` now take a `bg_image` too, which they lay over the padding box as CSS does. The DOM backend writes all three as CSS.
