---
section: performance
---
- **Typing into a long paragraph costs a key's words, not the paragraph's** (zgx-text, zgx): an editor's text is laid out from the prepared words the renderer draws it from, and a key prepares the words around it and breaks the lines it changes, keeping the rest. A mixed-direction or right-to-left paragraph is shaped by cosmic-text as before. On an M5, typing into the middle of an 8,000-character paragraph takes 4.8 M instructions a key, from 17.5 M (app CPU 2.6%, from 5.7%); 2,000 characters 3.4 M, from 5.2 M; 200 characters 2.6 M, from 2.8 M; a field of 1,200, 3.0 M, from 3.9 M.
