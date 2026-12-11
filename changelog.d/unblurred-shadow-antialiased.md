---
section: fixed
---
- **A square shadow with no blur is antialiased at its edges** (zgx-gpu): it was drawn as a blur of a thousandth of a point, a step at each pixel's centre, so an edge between device pixels (a 2 pt offset at 1.25x or 1.75x) left its pixel wholly covered or bare. It is now drawn as a ring round the shadow's box, outside the element's, antialiased as a border is and as Chrome fills it. Rounded unblurred shadows are drawn as before.
