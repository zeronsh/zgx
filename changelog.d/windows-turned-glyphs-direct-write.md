---
section: fixed
---
- **Turned text on Windows is drawn through DirectWrite, as Chrome draws it**: a glyph under a rotated or unevenly scaled transform is drawn by DirectWrite through that matrix, with Chrome's contrast, as upright glyphs already were. Its vertical scale goes into the em size, as Skia's DirectWrite scaler does. Drawn through swash's outlines instead, a turned line had 7% more ink than upright; Chrome's has the same.
