---
section: added
---
- Odin: `resource(load)`, `paged(load)` and `optimistic(state, next)` with `settle`, as Luau's `ui.resource`, `ui.paged` and `ui.optimistic`: loads keyed by the states they read, an earlier answer arriving after a newer load dropped, pages added a `more` at a time, and optimistic writes undone as their saves fail without going back over a newer one.
