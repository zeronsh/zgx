---
section: performance
---
- **A scrolling text area places only the lines coming into view** (zgx): lines kept in view keep their nodes as they were while the text, its layout, spans, colour, size, font and wrapping are unchanged, and the lines shaped for the last frame aren't looked up again. A long, unwrapped text area's scroll frame (100,000 lines, numbered) costs 265K instructions instead of 396K (−33%); its scene is the same frame for frame.
