---
section: fixed
---
- **A script near its memory limit collects as soon as it passes halfway** (zgx-script): once the VM holds more than halfway to `Limits::memory`, its next loop or call collects garbage. It waited for one interrupt in 64, so a loop making a megabyte of garbage an iteration could reach the limit, and stop with a memory error, before the collection came.
