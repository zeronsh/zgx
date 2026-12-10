---
section: changed
---
- **A Linux line in a system font has its baseline where Chrome's is at a device scale** (zgx-text, zgx-cosmic-text 0.19.17): when the font's descent rounds down in device pixels, the descent takes a pixel from the ascent, as Blink does for a font fontconfig places within the pixel (`FontMetrics::AscentDescentWithHacks`). So at 2x, DejaVu Sans at 13, 20 and 24 px draws its baseline a device pixel higher, as Chrome does. An app's own fonts (from bytes, as Chrome's web fonts) keep their rounding. Shaping marks each glyph from a font file with `CacheKeyFlags::SYSTEM_FACE`. Nothing changes at 1x or on macOS and Windows.
