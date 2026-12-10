---
section: added
---
- **Odin: what a component reads of its element, as Rust's `NodeHandle` does** (`bindings/odin`, zgx-c), through a ref:
  - `ui.layout_bounds(r)` is where the element is laid out, followed: an effect or computed value reading it runs again as layout moves or resizes it (`ui.ref_bounds` reads once).
  - `ui.after_layout(r, proc)` runs once after the next layout, before the frame is drawn; `ui.on_layout(r, proc)` after every layout that changes something, until the element goes.
  - `ui.ref_holds(r, inner)`, `ui.editing(r)` (a text field has focus: bare-key shortcuts give way), `ui.assistive_technology(r)` (followed), `ui.refresh_interval(r)`, `ui.pointer_at(r)` and `ui.text_geometry(r)`.
  - `ui.untracked(proc)` runs a proc whose reads the running effect doesn't follow; `ui.flush_sync()` runs what follows the states set so far now, even inside a batch.
  - `odin_parity` now also lists the methods of `Runtime`, `Signal`, `Effect`, `Context`, `Tasks` and `NodeHandle`, each mapped to its Odin proc or its reason.
