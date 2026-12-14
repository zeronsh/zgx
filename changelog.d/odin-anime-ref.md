---
section: added
---
- **Odin animates what holds a ref**: `animate`, `set_now`, timelines, `create_animatable`, `draggable` and the rest take a `Ref` as well as a selector, moving each element mounted with `ui.ref(r, animated = true)`, as Luau's anime takes refs: a list's cards each their own, with no id to name them by.
