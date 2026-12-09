---
section: added
---
- **Odin: container queries and scrollbar styles**: `ui.container()` makes an element a container, and `ui.when_container({min_w = 600}, {...})` gives styles while the nearest container above is within bounds, as Luau's `container` and `queries` (a new style slot, Odin's `SLOT_QUERY`, after the query's bounds). `ui.make_scrollbar_style({...})` makes a scrollbar's own look and timing, given to a scroll view, list or text area by `ui.scrollbar_style(s)`, as Luau's `scrollbar = {...}` (C: `zgx_scrollbar_style_new`). Headless tests read the scrollbar's boxes with `zgx_headless_scrollbar`.
