---
section: changed
---
- **On Linux, a face whose glyphs carry no hinting instructions is autohinted lightly** (zgx-swash): heights land on whole rows and widths stay as drawn, as Chrome hints under fontconfig's default slight hinting. Before, skrifa ran the TrueType interpreter for any face with a `prep` or `fpgm` table, and for a face like Geist, whose glyphs have no instructions, that hinted nothing, so cap heights fell inside a pixel. Faces with instructions, tricky faces, CFF faces and every other platform hint as before. Each face's autohinter styles are worked out once and kept for its later sizes. Against headless Chrome on Linux, text at 1x went from 1.60 to 0.55 of 255 a channel off.
