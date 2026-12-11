---
section: performance
---
- **An element owners add to takes its children as built** (zgx-script): the list of lowered children goes to its view as it is, not copied view by view into a new one (`children_vec`, as elements without owners already did).
