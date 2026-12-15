---
section: performance
---
- Devtools' layout warnings no longer walk the whole scene every frame of a scroll or animation: while layout keeps changing they are checked every 250 ms, and the layout it comes to rest at by the first frame 250 ms later (or when devtools ask). With devtools attached, a library scroll on an M5 spent 1.6–2.6% of a core on the check.
