---
section: fixed
---
- **A rounded shadow's ring curves as Chrome's does** (zgx-gpu): an unblurred, unmoved box shadow round a rounded box (`0 0 0 4px`, a focus ring) is drawn as a ring, its corners antialiased against the circle, where Chrome's raster fills the lines Skia flattens the circle to, a little inside it: along a 35 px pill's curve zgx's edge pixels covered up to four times Chrome's, 12 to 20 levels off on average. Its corners are now Skia's lines, stepped and snapped as its analytic edges are, and covered as exactly: within 2 levels of Chrome's at 1x, 1.25x and 2x. Only such rings take it (in the corners module), so other boxes draw as they did, at the same cost.
