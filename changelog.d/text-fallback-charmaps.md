---
section: performance
---
- **Text in fallback families finds each character's family for less** (zgx-text): a face's character map is read once per text, not once per character, and ASCII text skips grapheme segmentation, each character's family found once. A terminal's rows (which name fallback families) cost 3.1% fewer instructions in the gate's `terminal` cell, 4.5% in `terminal-slow`. The spans are the same.
