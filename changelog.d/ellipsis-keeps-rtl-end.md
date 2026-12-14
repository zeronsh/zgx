---
section: fixed
---
- **English cut by an ellipsis in a right-to-left box keeps its end, as Chrome does** (zgx-text). In a box running right to left, a line's start edge is its right, which is where English text ends. A `truncate` label used to keep its first words, ellipsis included. It now keeps its last words, with the ellipsis at the left, and the last row of a `line_clamp` does the same. Carets, hits and selections on such text refer to the source text it keeps. Chrome parity's `text_ellipsis` goes from 3.1 to 1.3 in CI's Linux image.
