---
section: performance
---
- **An indeterminate progress bar sweeps only while it shows**: its sweep stepped on a 16 ms timer from mount to unmount, so a window with one scrolled out of view, hidden, minimized or covered still woke about 60 times a second and ran its bindings. It now steps at the window's frames (at most 60 a second), only while the bar is on screen and its window shows, and picks up where time has it when it shows again. zgx-components' catalogue scrolled past its "Syncing" bar and left at rest takes 4–5 ms of CPU and 5 wakeups over 10 s instead of 41–49 ms and about 577 (M5, 3 runs each); with the bar in view it costs what it did.
