---
section: fixed
---
- **No crash drawing a page's glyphs on macOS after long use** (zgx-text): a batch of glyphs drawn on the system's threads (`text::glyph_images`) holds each Core Text font it found until every thread has drawn. Finding a later glyph's font could clear the font cache (64 fonts, or a face read again) and let go of fonts the threads still drew with: hours in, with the cache full of sizes, a page's redraw crashed in `CTFontGetBoundingRectsForGlyphs`.
