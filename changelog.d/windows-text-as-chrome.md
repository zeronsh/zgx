---
section: changed
---
- **Windows text is drawn as Chrome draws it there** (zgx-gpu, zgx-text): glyphs are DirectWrite's, asked as Chrome's Skia asks it (greyscale, grid fitting on, symmetric as the face's `gasp` says), swash's only for colour and pixel fonts; they keep their quarter-pixel places at every scale (below 2x they went on whole pixels), and light text takes Skia's text contrast for its luminance class (white text's half-covered pixel draws at 188; dark text keeps its coverage) instead of being firmed below 2x. Light text on Windows now looks heavier at 2x, and text at 1x keeps its subpixel spacing.
