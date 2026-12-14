---
section: performance
---
- **Luau elements lower their children into their own** (zgx-script): each child goes straight into its element's children, where a list of them was handed over and the element moved in and out of the call; where owners add, a childless element no longer goes through a call to learn it is not a mount point. A list's scroll step costs 0.15–0.22% less, and mounting 1,000 rows 0.17% less (0.38% with an owner adding).
