---
section: added
---
- **Odin: context, components and labels that follow a state** (`bindings/odin`): `ui.provide(name, value)` on an element and `ui.use_context(name)` below it pass a value down the tree as Rust's `compose::provide` does, `ui.component(proc)` builds a subtree whose lookups find its nearest provider, and `ui.label` takes a state as well as a text.
