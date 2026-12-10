---
section: performance
---
- **A font loads without building caches for a `kern` table it never kerns by** (zgx-harfrust 0.5.6): the table's per-subtable glyph sets are made when shaping first kerns by it, not as each face loads. A face with GPOS kerning as well (DejaVu Sans, Linux's usual font) never does, and the sets cost it some 350,000 instructions as it loaded. A face kerning by `kern` alone kerns as before.
