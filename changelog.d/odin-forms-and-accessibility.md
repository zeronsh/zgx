---
section: added
---
- **Odin: controlled controls**: `ui.on_change(f)` on a checkbox, slider, radio, segmented control, stepper or select hands the person's change to `f` instead of setting the value, which shows the app's until it changes it (an optimistic switch over a loaded record).
- **Odin: form fields**: `ui.field(&f)` binds a control or input to a `Form_Field` (its value state, `touched`, `error`, ref and submit): the value unless one is given, touched as it loses focus, its error heard, its ref held, and Enter in a one-line input submitting after the input's own key handler.
- **Odin: accessibility**: any element can say its `aria_role`, `aria_label`, `heading`, `level`, `selected`, `expanded`, `pressed`, `radio_item`, `live`, `description`, `error`, `value_text`, `aria_hidden`, `aria_modal`, `active_descendant`, and a `numeric` value with `adjust` and `adjust_keys`, fixed or followed from a state. A headless interface's `ui.describe(h, text, up)` reads what assistive technology hears of a node.
- **Odin: accordion and live select options**: `ui.accordion(open, sections)` opens one section at a time, each made as it opens; `ui.select_options(f)` lists a select's options with `ui.select_option` and runs again as what it reads changes.
