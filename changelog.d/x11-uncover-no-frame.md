---
section: performance
---
- **A window resized smaller on X11 draws each size once** (zgx-desktop): X11 says a window is no longer covered as each step of a shrinking resize uncovers it, where nothing it showed was lost, and zgx drew the whole window again for it. A raster window shrunk by Openbox's resize drew 1.7 frames a size, now 1, and the drag's CPU fell from 46% to 33% (`scripts/live_resize_probe.py`, the `resize-presents` probe).
