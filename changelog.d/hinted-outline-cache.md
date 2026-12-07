---
section: performance
---
- **A glyph rasterized again is drawn from its kept hinted outline** (zgx-gpu): each glyph was scaled and hinted every time it was rasterized, which a scene drawing its text again each frame paid for every frame. The hinted outline is now kept by glyph and size until the renderer rests, so the next raster skips the font's hinting program. The images are the same byte for byte. scroll-glass runs 4% fewer instructions.
