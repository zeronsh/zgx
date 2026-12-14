---
section: performance
---
- **A C or Odin interface's unnamed elements cost nothing more once an owner exists** (zgx-script `native`): an element no selector can name (no id, class, hook, role or label) is built as it is without owners, as a Rust view without a name is, and a tree or list row naming nothing is built on the plain path. Mounting 1,000 rows with an owner that adds elsewhere costs 3.4% less, and per row it now costs what mounting without an owner does. Mounts where owners add after every row cost 0.5–0.6% less.
