---
section: added
---
- **An Odin build owns what it makes with `ui.use_*`** (Odin bindings): `ui.use_state`, `ui.use_effect`, `ui.use_computed` and `ui.use_new(T)`, made in a component's build, a list or `each` row's, or what `show`, `switch_view` and `tabs` build, are that instance's, as Luau's `ui.use_state` is: each row has its own, and they are let go as what the build made goes (an effect stops, memory is freed). Before, a row's state and effects lived as long as the app, and an effect given a row's data ran on after the row went. `ui.release_state` lets go of a state the app made.
