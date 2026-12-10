---
section: added
---
- **A mask sizes and places itself in its box** (zgx, zgx-script, Odin): CSS's `mask-size` (`cover`, `contain`, a fraction of the box) and `mask-position` (fractions of the room to spare), following the box as it resizes: `.mask_size(MaskSize::Cover)` and `.mask_position(0.5, 1.)` in Rust, `mask = { bitmap, size = "cover", position = { 0.5, 1 } }` in Luau, `mask_size(.Cover)` and `mask_position(0.5, 1)` in Odin. Placed so, a mask lies on whole device pixels, as Chrome's does.
