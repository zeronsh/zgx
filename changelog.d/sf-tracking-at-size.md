---
section: changed
---
- **The system font on macOS is tracked at its size, as Chrome tracks it** (zgx-text): SF's tracking table (`trak`) now applies at the size text is drawn at, where before it applied at 12 px, at any size. Text in the system font is a little narrower than before from 13 to 22 px, and a little wider at 24 px and above: a 20-character line at 16 px is about 6 px narrower. Every glyph's advance is within 0.02 px of Chrome's. Wrapped text may break at a different word, and a width fitted to a string may need checking. Other faces with a tracking table (SF Rounded, New York, SF Compact) take theirs at their size too.
