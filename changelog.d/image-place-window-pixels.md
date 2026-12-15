---
section: fixed
---
- **A fitted picture lands on the pixels Chrome paints it on** (zgx): a picture placed in its box (`object_fit`, `object_position`) in a box between device pixels is snapped from where its edges lie in the window, as Chrome snaps an image's content rect, not from its box's own pixels (which put it a row off).
