---
section: fixed
---
- **A group that comes to rest at a fraction of a pixel draws once more on the pixels** (zgx-gpu, zgx-desktop): a moving opacity group or blur keeps its texture as it goes, and once it stops off the window's pixels, it draws again on them in one more frame, as Chrome rasterizes a layer again when its move ends. There's no cost while it moves, and the window is idle after that one frame (`GpuRenderer::wants_settle`, `settle_damage`).
