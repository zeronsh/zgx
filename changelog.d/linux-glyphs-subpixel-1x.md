---
section: changed
---
- **Text at 1x on Linux keeps its glyphs' places within the pixel** (zgx-gpu): glyphs go on quarter-pixel places below 2x as on macOS, as Chrome places them on Linux under fontconfig's default slight hinting (whole pixels are now Windows' alone). Against headless Chrome on Linux (`scripts/parity/run.py`), text at 1x went from 3.31 to 1.60 of 255 a channel off, all scenes from 1.36 to 0.79.
