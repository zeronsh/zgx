---
section: changed
---
- **A list of shadows lies as CSS's does: the first on top** (zgx-gpu, zgx-desktop's software raster): `shadows` and `inset_shadows` (Luau's `shadow` and `inset_shadow` lists) drew in order, so the last covered the others, where CSS's `box-shadow` and zgx's own DOM backend put the first over the rest. A box whose shadows overlap now shows the first one's colour where they meet: reverse a list written for the old order. One shadow, or shadows that don't overlap, look as they did.
