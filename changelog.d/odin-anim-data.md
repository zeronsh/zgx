---
section: added
---
- **Odin's animation handlers run with their data**: `Animate.data`, `On_Scroll`'s and `Draggable_Params`' `data`, and a `data` argument to `spring_to`, `animation_then`, `scope_add` and `timeline_call` are `context.user_ptr` while their handlers run, so cards sharing one set of handlers each hear their own.
