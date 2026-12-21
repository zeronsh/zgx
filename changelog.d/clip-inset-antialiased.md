---
section: fixed
---
- **A clip inset's edge between device pixels cuts antialiased** (zgx): `clip_inset` (CSS `clip-path: inset()`) with an edge between device pixels cut on the nearest pixel. It now cuts that pixel partly, as Chrome's `clip-path` does: the clip takes the whole pixels around the inset box, and a square rounded clip of the box cuts the edge within. An edge on a pixel cuts there, as before.
