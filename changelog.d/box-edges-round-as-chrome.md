---
section: changed
---
- **A box edge half a device pixel off the grid rounds right or down, as Chrome's does** (zgx): with a window's pixel scale set, zgx puts each box edge on its nearest device pixel, but an edge exactly half a pixel off went left or up. A box centred to a half pixel, or laid out at x.5, painted one pixel left of or above where Chrome paints it. Edges now round as Blink rounds a box's painted rect (`floor(v + 0.5)`), for fills, borders, rounded boxes and clips alike. Siblings that share an edge still share it. Chrome's parity harness now draws with the pixel scale set, as a window does. Its fractional-rect scene went from a mean difference of 5.2 to 0 at 1x (0.57 to 0 at 2x), and rounded rects from 1.9 to 0.11.
