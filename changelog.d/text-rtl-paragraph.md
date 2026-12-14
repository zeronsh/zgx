---
section: fixed
---
- **A right-to-left box's text runs right to left as a paragraph, whatever its letters** (zgx, zgx-text): text under `direction(Direction::Rtl)` gives its paragraphs that direction, where they took their first strong letter's, so English in a right-to-left box ends in its full stop on the left, as CSS's `direction: rtl` draws it. Chrome parity `text_align` on macOS goes from 0.95/0.99/1.01 to 0.04/0.09/0.06 at 1x/1.5x/2x.
