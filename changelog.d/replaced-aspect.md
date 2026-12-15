---
section: fixed
---
- **An image or SVG with an aspect ratio and one size takes the other from the ratio**, as CSS's `aspect-ratio` on a replaced element: an image `w(200.).aspect_ratio(4.)` of 40×20 pixels is 200×50, where it was 200×20, and an SVG no longer keeps its 24-point default height. `svg()`'s 24×24 default is now its base style, which any `w`, `h` or `size` replaces.
