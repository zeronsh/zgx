---
section: fixed
---
- **Content that moves by itself in a scrolling view leaves nothing behind** (zgx): a frame that changed enough places to keep its damage on a grid didn't repaint where the scroll's copy had carried the old pixels, so a held header or a list moving against the scroll dragged stale slabs along.
