---
section: fixed
---
- **An Objective-C exception no longer ends the app** (zgx-desktop): one AppKit raises during a turn or a frame is contained and reported as a panic is, where it aborted the process. `panic_is_contained()` tells an app's panic hook which panics don't end it.
