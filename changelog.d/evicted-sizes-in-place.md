---
section: performance
---
- **A result evicted from a box's layout cache keeps its size without allocating** (zgx): the size goes straight onto the box's own list of sizes, which never grows past the 32 it keeps, not into a list of its own made for each eviction. A dragged split view lays out in 1.64% fewer instructions, a playing video in 0.11% fewer.
