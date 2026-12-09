---
section: fixed
---
- **A layer laid out between device pixels composites on them** (zgx-gpu): a layer (an isolated subtree, a group's opacity) whose box starts on a half device pixel, as 125 pt does at 1.5x, smeared each edge over two pixels; its texels now start from its box as painted, on pixels, as Chrome's compositor places a layer moved by a translation alone.
