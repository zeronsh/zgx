---
section: fixed
---
- A transformed layer's edges are covered out to its content's enclosing texels, as Chrome's compositor edges a layer's quad, not at its box's own edges. A layer shown smaller and rasterized at that scale covered its box's edges twice, once in its raster and once in its composite, and showed them lighter than Chrome does.
