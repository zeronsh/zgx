---
section: performance
---
- **A new word costs one allocation less** (zgx-text): a word shaped for the word cache gets exactly the room its glyphs need, so a word of one to three glyphs isn't moved again when the cache keeps it. Mounting a page of text no one has measured yet (the gate's `mount-text` cell) costs 0.35% fewer instructions.
