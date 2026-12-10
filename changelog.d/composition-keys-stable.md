---
section: changed
---
- **Luau's composition keys are stable** (zgx-script): `ui.contribute`'s `before`, `after`, `replace`, `prepend`, `append`, `remove`, `wrap` and `priority`, and `ui.filter`'s props, handlers and `priority`, are part of the API, kept as they are. `ui.slot` stays deprecated: a named element is a slot already, which `ui.contribute { target = "#name", append = node }` reaches.
