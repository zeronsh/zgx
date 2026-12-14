---
section: performance
---
- **Making a Luau element with a few children allocates no list for them as they are read** (zgx-script): an element's children, read from its table before they are sorted into place, stay on the stack for up to four. A list was made and dropped for every element with children. Mounting 1,000 Luau rows takes 0.1% fewer instructions (`mount`), 0.18% fewer composed and 0.09% fewer wrapped.
