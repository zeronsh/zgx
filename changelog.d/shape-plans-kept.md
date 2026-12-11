---
section: performance
---
- **Text in many scripts and styles makes each shape plan once** (zgx-text): up to 32 of harfrust's shape plans are kept per font system, where 6 were. A feed mixing scripts, faces and features (Latin, CJK, Cyrillic, Devanagari, bold, code) used more than 6, so its words kept making plans again: a chat app's start of 1,000 such messages spent 7% of it there. The plans kept take at most about 34 KB, up from 9 KB.
