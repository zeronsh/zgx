---
section: added
---
- **Odin: an overlay can build its panel as it mounts** (`bindings/odin`): `ui.lazy(false)` on a modal, popover, menu or layer builds its panel at once, as Rust's `View::lazy(false)` does, so what is inside is found and in the accessibility tree before it opens; by default it is built the first time it opens.
