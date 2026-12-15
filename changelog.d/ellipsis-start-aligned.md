---
section: fixed
---
- **A line cut by its ellipsis starts where its text starts** (zgx-text): a centred or right-aligned label too long for its box, with `truncate` or a one-line `line_clamp` and an ellipsis, was cut and then aligned, so it sat a few pixels right of a left-aligned one. CSS sets a line whose content overflows from its start and cuts it at its end, and now zgx does the same. Chrome parity's `text_ellipsis` scene goes from 5.8 to 3.1 at every scale in CI's Linux image. Its remaining gap is left-to-right text in a right-to-left box, which Chrome cuts at its visual end.
