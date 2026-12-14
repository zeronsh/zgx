---
section: fixed
---
- **A box shadow runs under an opaque box's antialiased edge** (zgx-gpu): as Chrome's `PaintNormalBoxShadow` does, under a box whose background colour is opaque (and not faded by its opacity), the shadow's hole is a logical pixel smaller, so the box's edge pixels no longer show a light seam of what lies under both (Chrome 214, zgx 191 on one edge pixel of a spread ring).
