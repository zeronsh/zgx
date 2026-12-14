---
section: performance
---
- **An Odin sorted view re-places only the record written** (bindings/odin): `ui.sorted_records` moves a record that is added, taken out or written to its new place with a binary search, as Luau's `ui.sorted` re-places only the rows written. Before, it sorted the whole list again on every write. Over 1000 records, a write asks `less` some twenty times instead of thousands. The view sorts everything again only when a state its `less` or `keep` reads changes, or a record moves.
