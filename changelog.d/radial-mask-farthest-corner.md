---
section: fixed
---
- **A radial mask off its box's middle is CSS's `farthest-corner` ellipse** (zgx): `mask_gradient(Gradient::Radial { .. })` (Luau's `mask_radial`, Odin's) took the box's shape about any centre; it now takes the farthest sides' shape, as `bg_radial` and CSS's `radial-gradient` do. Centred, nothing changes.
