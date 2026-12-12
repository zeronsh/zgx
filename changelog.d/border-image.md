---
section: added
---
- **A box's border can be drawn from a picture cut in nine: `border_image`** (CSS's `border-image`; Luau and Odin, Rust's `border_image`, hidden for now): a path, a bitmap or a linear gradient the size of the box, cut where `border_image_slice` says (`"30"`, `"25% fill"`), its pieces as wide as `border_image_width` says (by default the border's widths) and its edges filling their sides as `border_image_repeat` says (`stretch`, `repeat`, `round`, `space`), in CSS's syntax. It takes the border's place; the DOM backend writes CSS's `border-image-*` (an image as `none`, as a background layer's is). `border-image-outset` isn't drawn: a box's decoration draws inside it.
