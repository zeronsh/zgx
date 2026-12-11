---
section: added
---
- **A box takes CSS's list of background layers: `bg_layers`** (Luau, Odin's variadic `bg_layers(..Background_Layer)`, its gradients and bitmaps as yet; Rust's `bg_layers`, hidden for now): each layer a table of the box's background properties for it (a `gradient` or a `bg_image`, a path or a bitmap, and its `bg_size`, `bg_position`, `bg_repeat`, `bg_clip` and `bg_origin`), the first on top. What a layer leaves unset is the box's `bg_clip`, `bg_size`… (shorthands for every layer) or else CSS's default, and the box's `bg` colour lies under them all, cut to the last one's clip. The DOM backend writes CSS's comma lists (an image layer as `none`: it draws no `bg_image` yet).
- **Background tiles laid once lie on whole device pixels** (a `no-repeat` side, as Chrome snaps them), and **translucent gradient tiles no longer overlap** where they meet (the row or column where one starts was painted twice).
