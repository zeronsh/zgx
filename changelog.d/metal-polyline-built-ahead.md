---
section: performance
---
- **A window's first canvas stroke on macOS loads its shaders, rather than translating and compiling them** (zgx-gpu): the direct Metal path's polyline strokes are translated to MSL ahead (`polyline.metal`) and compiled to a Metal library when zgx-gpu is built, as the first frame's shaders already are. Loading it takes 18 µs on an M5. Before, naga's translation took about 1.1 ms, and Metal's compile took about 100 ms the first time after an install or a system update, when its shader cache misses.
