---
section: changed
---
- **Odin's `ui.component` is Luau's** (Odin bindings): `ui.component(card, Card{title = "Disk"}, {ui.id("disk"), child})` makes an instance of `card :: proc(c: ^Card) -> ui.Node` as Luau's `Card { title = "Disk", id = "disk", child }` does. It is built as it mounts with its own copy of the props, freed as it goes; `use_state`, `use_effect`, `use_computed` and `use_new` in it are its own; an `id` or `class` names it for selectors; and its child nodes show where its tree puts `ui.children()`. `ui.component(build)` takes no props, and `ui.component(build, data)` still gives `build` a pointer as it is. C trees get the same through `kind::CHILDREN` and `extra::BUILD_FREE`.
