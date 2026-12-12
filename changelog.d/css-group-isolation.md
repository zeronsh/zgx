---
section: fixed
---

- **A blended view mixes within the groups CSS isolates, and `isolation` is a CSS string** (zgx, zgx-script, zgx-dom, Odin): a translucent view, or one with a colour filter (`brightness`, `contrast`, `saturate`), holding a `mix-blend-mode` view now paints as one group, so the blend mixes with what the group holds rather than with the page under it, as Chrome's does (a blend alone in a faded card was 86 off Chrome's pixels on average). `isolation = "isolate"` (Luau and Odin) and `.css_isolation("isolate")` (Rust) isolate a view as `layer = true` does, and the DOM writes `isolation:isolate` for an isolated view.
