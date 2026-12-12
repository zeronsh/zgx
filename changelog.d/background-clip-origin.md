---
section: added
---
- **A background is cut to and laid over CSS's boxes: `bg_clip` and `bg_origin`** (Luau, Odin; Rust's `bg_clip`/`bg_origin`, hidden for now, laid as `Background::Layers`): `"border-box"`, `"padding-box"` or `"content-box"`, as CSS's `background-clip` and `background-origin`. `bg_clip = "padding-box"` keeps a box's colour or gradient from under a translucent border; `bg_origin` lays a gradient over another box, repeated out to the clip. Image and shader backgrounds keep the border box. The DOM backend writes both as CSS.
