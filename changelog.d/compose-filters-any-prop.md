---
section: added
---
- **Filters take any style, an element's classes and its handlers** (zgx-script, zgx-c): `ui.filter { target, w = fn, style = { … }, class = fn, on_click = function(original, …) … end }` passes any style, the classes, or a handler (given the element's, to call or not) through a function, or sets a prop to a value or a state; `Composition::filter` takes the same props, and C's `zgx_filter_number` and `zgx_filter_handler` (Odin's `ui.filter` with a `proc(f64) -> f64` or a `proc() -> bool`) a style's number and whether a handler runs. Native trees' elements and Rust points take style and `on_click` filters, from scripts and native owners alike (unstable).
