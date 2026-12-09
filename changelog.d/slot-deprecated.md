---
section: changed
---
- **`ui.slot` is deprecated** (zgx-script): a named element is an extension point already: `ui.column { id = "sidebar" }` takes `ui.contribute { target = "#sidebar", append = node }` and all else owners do at an element. `crates/zgx-script/examples/composed` (and `composed_rust`, and Odin's `examples/composed`) is an app of three empty regions that owners alone fill, wrap and filter.
