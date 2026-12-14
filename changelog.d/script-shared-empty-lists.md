---
section: performance
---
- **A Luau element without classes allocates nothing for them** (zgx-script): every node without a `class`, and every template field without a path (`{count}`), shares one empty list. An empty `Rc` list still allocated its counts, once per element made. Mounting 1,000 Luau rows takes 0.95% fewer instructions (`mount`), 1.5% fewer composed and 0.8% fewer wrapped.
