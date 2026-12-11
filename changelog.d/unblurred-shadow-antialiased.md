---
section: fixed
---
- **A shadow with no blur is antialiased at its edges, and a shadow runs under an opaque box's edge** (zgx-gpu): an unblurred box shadow was drawn as a blur of a thousandth of a point, a step at each pixel's centre, so an edge between device pixels (a 2 pt offset at 1.25x or 1.75x) left its pixel wholly covered or bare, and a rounded focus ring (`0 0 0 4px`) came out stair-stepped. A square one, or one not moved, is now drawn as a ring round the shadow's box, antialiased as a border is and as Chrome fills it. And as Chrome does, under a box whose background colour is opaque a shadow reaches a point in under the box's edge, so the edge no longer shows a light seam of what lies under both.
