---
section: fixed
---
- **A window drawn on the raster shows on Windows** (zgx-desktop): where the only adapter is a software one (WARP, the Basic Render Driver: a VM, a server, CI), a window drawn by the software raster now has the surface its frames are copied into, so it shows on screen and in captures. Before, it was made for DirectComposition alone, the raster's frames had nowhere to land, and the window showed what was behind it.
