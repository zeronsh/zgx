---
section: fixed
---
- **A text shadow lies its offset off its glyphs, fractions of a pixel included** (zgx-gpu): at a fractional scale, a sharp shadow's glyphs are drawn again at their own quarter-pixel positions, its offset's fraction on, and a blurred one is placed at its exact offset. Both were rounded to whole device pixels, so a 1 px shadow at 1.5x lay 2 pixels off, not Chrome's 1.5. A shadow's row is rounded as its glyphs' are. text_shadows_wrapped at 1.5x goes from 0.97 per pixel to 0.12 against Chrome 158 on Linux.
