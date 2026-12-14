---
section: fixed
---
- **A right-to-left or right-aligned field's text meets its padding, and its caret lands on Chrome's column** (zgx): the text kept a point of room past its end, which Chrome's input doesn't (its text aligns where a div's does), so it sat a point left of Chrome's. The caret now rounds to device pixels in the line's box, the aligned line's offset included, then is kept inside the field, as Blink's is. Before, it rounded from the text's own start and fell a device pixel left of Chrome's at 1.25x and 2x.
