---
section: changed
---
- **`start` and `end` alignment follow a flex line's own direction**, as CSS's `flex-start` and `flex-end` (and Tailwind's classes) do: a `row-reverse` row of items narrower than it packs them at its right, its first item outermost, where it packed them at its left; under `wrap_reverse`, `items_start` puts a shorter item at its line's bottom. Unreversed rows and columns, and grids, lay out as before.
