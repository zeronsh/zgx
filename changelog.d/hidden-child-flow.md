---
section: performance
---
- **A row holding an empty region is laid out as a row** (zgx): a `show` or `switch` showing nothing is out of layout (`display: none`), and that alone sent its row or column to the flex/grid engine, which measured every text in it again for its widest and narrowest sizes. Such a row is now laid out as rows are, with its hidden children placed at no size, as before. The layout is the same; a Luau library list with a `show` beside each title (the retry button of a row that failed) runs 8% fewer instructions a scroll, and a chat 2.5% fewer.
