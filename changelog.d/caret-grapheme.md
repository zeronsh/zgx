---
section: performance
---
- **Typing into a long paragraph costs about a tenth less** (zgx-text): a caret finds the grapheme it sits in from its own byte, not by walking every grapheme from the start of the text. On an M5, typing into the middle of an 8,000-character paragraph took 17.5 M instructions a key, from 19.9 M; 2,000 characters 5.2 M, from 5.9 M; a field of 1,200, 3.9 M, from 4.3 M.
