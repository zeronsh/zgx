---
section: fixed
---
- **A face that kerns into the space keeps its pairs across words** (zgx-text, zgx-cosmic-text): in the macOS system font (SF), a comma, full stop or ellipsis before a space now sits as close to it as in Chrome: up to a pixel closer at 24 px, 0.24 px at 20. zgx shaped each word apart from the space after it, so SF's pairs for those glyphs never applied. A face whose `GPOS` kerns a pair into the space now shapes a word before one together with it, and is found once, as the face loads. Blink shapes such a face's runs whole (`HasSpaceInLigaturesOrKerning`). Other faces shape word by word as before. On macOS, Chrome parity's `text_sizes_system` goes from 1.08 / 1.11 / 1.16 to 0.15 / 0.07 / 0.06 at 1x / 1.25x / 2x.
