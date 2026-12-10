---
section: performance
---
- **macOS draws an app's first text 3 ms sooner** (zgx-text): the system font's Core Text face is read as the first face of its bytes (0.1 ms) instead of from the whole of SFNS.ttf, whose 369 named faces took 3.3 ms of every app's first frame on an M5. Its glyphs are the same.
