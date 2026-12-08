---
section: changed
---
- **A `TestApp` fires zgx's own timers in `settle`, as a window's event loop does** (zgx-script testing): a `zgx::timer::sleep` (a list estimating its rows, a task's pause) wakes on the app's thread when it settles, and no timer thread is made for it. A test's (and a bench's) timing no longer depends on when another thread wakes.
