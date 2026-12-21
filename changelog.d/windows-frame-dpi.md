---
section: fixed
---
- **A window's saved frame on Windows keeps its size across monitors and DPI** (zgx-desktop): one saved on a monitor since disconnected opened where Windows put it, one on a monitor of another scale was resized on its way there, and a window closed while fullscreen saved the monitor as its frame. Frames now keep the DPI they were saved at (older ones still read).
