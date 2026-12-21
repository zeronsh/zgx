---
section: changed
---
- **Image masks are filtered between their texels** (zgx-gpu, zgx-desktop): a `mask` drawn larger than its image (and a `mask_gradient`, whose mask is a texel a point, past 1x) ramps between texels, as Chrome draws `mask-image`, instead of stepping from one to the next. Its edges are held, and nothing shows past it, as before.
