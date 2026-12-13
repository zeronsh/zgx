---
section: performance
---
- Laying out a text's glyphs for drawing no longer calls into libm for each glyph's place on x86-64 (two calls per glyph, `fmaf` and `truncf`): terminal-pictures −0.16%, scroll-glass −0.08% in instructions.
