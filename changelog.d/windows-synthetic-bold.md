---
section: fixed
---
- **Windows draws synthetic bold**: a glyph bold is asked of a face without a bold (`font_weight` 700 of a one-weight font) is its outline stroked and filled, as Chrome's Skia draws it there, rather than DirectWrite's glyph of the face as it is, which drew no bolder than regular text.
