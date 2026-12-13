---
section: fixed
---
- **A root `<svg>`'s CSS background fills its box** (zgx-gpu's SVG raster): `style="background:…"` (the shorthand as well as `background-color`) is painted behind the content over the whole box, the bands a fitted `viewBox` leaves included, as Chrome paints it. Before, the shorthand was ignored and `background-color` covered only the view box.
