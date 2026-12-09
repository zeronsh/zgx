---
section: changed
---
- **zgx-dom writes a view's id once, as the element's own `id`** (zgx): `View::id` (and a script's `id`) became the DOM's `id`; the `data-id` attribute it was also written as is gone, so a page, test or style finding an element by `[data-id=…]` finds it by `[id=…]` (or `#…`) instead.
