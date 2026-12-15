---
section: fixed
---
- **A grid item's percentages count from its grid area**, its containing block in CSS: `padding: 0 10%` on an item in an 80-wide track is 8 a side (Chrome's), margins or not, where it was 10% of the whole grid's width. While the tracks are sized from their content, such percentages count from nothing, as CSS resolves cyclic percentages.
