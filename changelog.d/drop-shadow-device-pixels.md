---
section: fixed
---
- **A drop shadow lies on whole device pixels from what casts it** (zgx-gpu): its offset is rounded down to the target's pixels, as Chrome's is. 3 points at 1.25x are 3 pixels, not 3.75, and -3 points are -4. Before, the shadow was drawn between pixels at 1.25x, 1.5x and 1.75x: a column a quarter covered, and text shadows about a pixel off Chrome's.
