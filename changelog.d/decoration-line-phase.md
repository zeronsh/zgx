---
section: fixed
---
- **Underlines and other text decorations start where their text truly starts** (zgx-gpu): a line now lies the same fraction of a device pixel past its origin's pixel as its text's glyphs, as Chrome draws it, not up to most of a pixel before them (half a pixel at 1.25x for a text 10 points in). A wavy line's tiles start on the device pixel nearest the line's start, as Chrome's shader repeats them, so a wave starting part way along a text is crisp rather than blurred between two pixels.
