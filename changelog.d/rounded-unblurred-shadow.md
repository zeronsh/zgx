---
section: fixed
---
- **A rounded shadow with no blur is antialiased at its edges and curves** (zgx-gpu): it was drawn as a blur of a thousandth of a point, a step at each pixel's centre, so its curves and any edge between device pixels (a 2 pt offset at 1.25x or 1.75x) came out wholly covered or bare. Its corners' tile now holds the rounded box antialiased across a device pixel, as Chrome fills it, read as a blurred shadow's tile is; a corner too round for the largest tile is drawn as before.
