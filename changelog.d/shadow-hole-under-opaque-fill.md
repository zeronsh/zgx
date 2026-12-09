---
section: fixed
---
- **An opaque box's shadow lies whole under its antialiased edge, as Chrome's does** (zgx-gpu, zgx-desktop): where a box's background colour is opaque, its outer shadows are cut away one CSS pixel inside it, as Chrome's `ClipToBorderEdge` cuts them. Round a rounded corner the box's edge used to be drawn over a shadow already thinned by that edge's cover, up to 10 levels lighter than Chrome's.
  - A translucent or gradient background, or a box under opacity, keeps the cut at its edge: the shadow doesn't show through it.
  - zgx-desktop's software raster cuts the same.
