---
section: fixed
---
- **A rich text's run starts where Chrome starts it** (zgx-gpu): on macOS and Linux, the text before a run on its line counts as wide as it is up to the next 64th of a pixel. Blink's layout does the same for an inline item (`ShapeResult::SnappedWidth`), and the run's glyphs move over by that much. In 16 px Geist, "Before " is 52.368 pixels wide, so a span after it drew its "j" and "p" a quarter pixel left of Chrome's (the decoration parity scenes); they now land in Chrome's quarters.
