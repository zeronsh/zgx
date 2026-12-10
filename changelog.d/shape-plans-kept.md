---
section: performance
---
- **Shaping keeps 32 shape plans, the last used looked at first** (zgx-cosmic-text 0.19.17): not 6 in the order they were made. An app's text uses more than six faces and scripts at once (bold, italic and mono runs, fallback faces for CJK, Cyrillic, Devanagari and emoji), and each plan made again walks its face's GSUB and GPOS: an app's first frame made 600.
