---
section: performance
---
- **Scrolling a long editor costs a fifth less** (zgx): each line it shows is found in its text with one search, and its shaped layout with a fast hash, not std's SipHash. The gate's editor-scroll counts 22.6% fewer instructions, note-fence 17.5% and note-letters 16.5%.
