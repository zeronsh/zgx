---
section: performance
---
- **The polyline strokes' module is parsed when zgx-gpu is built** (zgx-gpu): canvas strokes and paths read back naga's module, as the quads' and image effects' modules already did, rather than parsing their WGSL at the first one drawn: 25 µs where the parse took about half a millisecond on an M5.
