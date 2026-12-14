---
section: performance
---
- A change's layout walk ends at an ancestor an earlier walk this frame already marked, instead of climbing to the root again: mounting a row walks its ancestors once, not once per node.
