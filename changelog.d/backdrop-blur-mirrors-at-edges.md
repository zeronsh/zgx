---
section: fixed
---
- **A backdrop blur mirrors at its own edges, as Chrome's does**: the GPU renderer blurs a wide backdrop at a fraction of its size, and where the area's edge fell inside one of those coarse texels it mirrored at the texel's edge instead, a few pixels past the area: up to 24 levels off in the last columns over a sharp edge. Its slots now reach past the area with its pixels mirrored there. Chrome parity on macOS: backdrop_blur 0.43 → 0.39 (1x), backdrop_fractional 0.50 → 0.35 (1.25x), blur_edges 0.41 → 0.33 (1x) and 0.42 → 0.34 (2x).
