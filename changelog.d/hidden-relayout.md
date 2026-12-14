---
section: performance
---
- **A hidden element isn't laid out again with its parent**: an element hidden by `display: none` (a removed mount point's, a closed panel's) was measured again, and its children placed again, each time its parent was laid out (each frame something beside it grew). Now it is laid out once as it hides, and again only as it changes: a hidden element holding twenty children walks as many nodes a frame as one holding one box.
