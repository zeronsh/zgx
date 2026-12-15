---
section: performance
---
- **A text area with a border drawn over its content scrolls by copying its pixels** (zgx-gpu): an editor's `border_over` ring no longer counts as painting over the whole scroll view, so a scroll repaints only the strip coming into view and the ring, not the whole view each frame. On a 100k-line editor, 900×700 at scale 2, a scroll frame repaints 173K pixels instead of 2.34M, and its CPU falls from 2.20M to 0.93M instructions (callgrind, renderer over a no-op GPU).
