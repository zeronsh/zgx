---
section: performance
---
- **A face's AAT subtable caches are made when a shape first applies the table** (zgx-harfrust 0.5.6): not when the face is loaded. A face whose GPOS kerns never reads its legacy `kern` table, and making its caches walked every glyph the table names: hundreds of thousands of set insertions for an app's fallback faces at its first frame.
