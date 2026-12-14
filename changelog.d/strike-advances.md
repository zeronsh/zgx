---
section: fixed
---
- **On Linux, emoji from a bitmap-only face advance as Chrome's do** (zgx-cosmic-text, zgx-swash): a face of bitmap strikes alone, such as Noto Color Emoji's CBDT, advances each glyph by its strike's width scaled to the text's size (136 at 109 ppem: 39.93 px at 32 px), as Chrome's FreeType path does, where zgx took `hmtx`'s 2550 of 2048 (39.84). Text after an emoji now starts where Chrome's does, not a tenth of a pixel left per emoji before it.
