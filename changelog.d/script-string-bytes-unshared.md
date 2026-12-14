---
section: performance
---
- **Reading a Luau string's text allocates nothing** (zgx-script): an element's text, keys and other string values are read where the string lies. Each read used to share the string's reference, and the first share allocated a count. Mounting 1,000 Luau rows takes 0.4% fewer instructions (`mount`), 0.67% fewer composed and 0.33% fewer wrapped.
