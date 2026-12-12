---
section: changed
---
- **`fade_edges` bands lie on their box as drawn at fractional scales** (zgx): a fade's box goes on whole device pixels where its walk snaps the boxes it fades, as Chrome lays a mask on its box as drawn. At 1.25x a box laid out from 12.5 pixels, drawn from 13, now fades from 13, not half a pixel early (and ends half a pixel later at its far edge). Fades inside a transformed layer, and at whole scales, are as they were.
