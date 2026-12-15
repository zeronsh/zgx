---
section: fixed
---
- **A flex child grows from its base size, not from a minimum holding it larger**, as CSS 9.7 has it: in a 280-wide row of grow 1 (`max_w 50.5`), grow 1 and grow 3 (`min_w 120`) the children are 50.5, 57.375 and 172.125 (Chrome's), where they were 32, 32 and 216; and a line that grows never switches to shrinking partway when a minimum stops one child.
