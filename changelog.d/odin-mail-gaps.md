---
section: added
---
- **What the Odin mail port needed** (zgx-c, `bindings/odin`): `ui.ref_size(r)` follows an element's width and height, as Luau's `ref.width` does (a container query); `ui.selected` and `ui.label` take a proc, asked again as the states it reads change; `ui.peek` reads a scroll state; `ui.sorted_records` with no `less` filters in the list's order, and its `before` proc reads the states `keep` compares with once a pass rather than once a record (a search over 4,000 mails: 3.1 to 1.3 million instructions a keystroke). A headless test clicks by id or target (`ui.click_target`) and a list's row by place (`ui.click_row`), as Luau tests do. Native elements keep their id under a tooltip and once their tree is built again as the app first animates.
