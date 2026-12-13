---
section: performance
---
- **A window that can't keep its frame stops walking it whole each frame to try**: the GPU renderer keeps a window's frame to patch small changes into, and chose to keep from what changed, not from what the window holds. A window with an item drawn in a layer of its own (group opacity, a filter) walked its whole paint each frame to keep it, then found it couldn't and drew as usual, scrolling included. That refusal now counts as a kept frame lost: the next frames walk only their damage until frames changing leaves alone would patch again. Scrolling zgx-components' catalogue at 120 Hz on an M5 at 2x takes 171 µs of main-thread CPU a frame instead of 221 (process 3.87% of a core instead of 4.52%, medians of 5 runs).
