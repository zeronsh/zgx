---
section: fixed
---
- **A click on a maximized window's `window_drag` region leaves it maximized on Windows** (zgx-desktop): the move loop un-maximizes as it starts, so the move waits for the pointer to leave the press by the drag threshold, as it does on Linux. A fullscreen window isn't moved at all.
