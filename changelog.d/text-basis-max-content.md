---
section: changed
---
- **A row its children overflow shrinks a text from its max-content width, as CSS does** (zgx): a child sized by its content is based at its width unwrapped, not wrapped in the room, so it gives up its share in proportion to that. A one-line text beside a box 20 wide in a row 120 wide is now 104.87 and the box 7.13, as in Chrome and taffy, where they were 96 and 16. A look change in rows that overflow.
