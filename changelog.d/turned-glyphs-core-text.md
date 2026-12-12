---
section: fixed
---
- **Turned text's glyphs are Core Text's on macOS** (zgx-text): text drawn in device space under a turn or an uneven scale rasterizes its glyphs through Core Text with the map, smoothed as upright text is, as Chrome draws them, rather than as swash's outlines filled flat. A rotated line now matches Chrome's to within its own GPU/software noise.
