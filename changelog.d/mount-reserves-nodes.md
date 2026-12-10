---
section: performance
---
- **A long list's nodes and effects get their room at once** (zgx): an element mounting more children than a list's first room reserves the scene's node slots and the runtime's effect slots for as many as its first child's views, times the children (to 64 views a row), past the freed slots they take first. Grown one by one, both tables doubled, moving every node and effect they held each time. Mounting 2,000 rows (mount) is 1.59% fewer instructions, new text (mount-text) 1.60%.
