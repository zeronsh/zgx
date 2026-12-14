---
section: added
---
- **Odin's `ui.show` takes a proc as Luau's takes a function** (zgx-c, `bindings/odin`): `ui.show(proc(p: ^Paper) -> bool {…}, then, otherwise, p)` (or a `proc() -> bool`) is read again as the states it reads change, and builds the other branch only when its answer turns, with no state made for it. A row deciding for itself no longer needs a `ui.use_computed` per row: in the Odin library example (2,000 papers, scrolled 600 points at a time) a row mounts at Rust's cost, where the computed state per row cost 11k instructions (1.5%) more. C passes a `(data, user) -> bool` function as the show's `when` (`TAG_FN`).
