---
section: added
---
- **Odin: effects, timers and refs**: `ui.effect` and `ui.batch`; `ui.every` and `ui.after` on zgx's clock (the app woken only as one fires; `ui.stop`, `ui.running`) and `ui.now`; `ui.on_cleanup` on any element; and `ui.ref`, held by elements with `ui.ref(r)`, to `ui.focus`, `ui.blur`, `ui.select_all`, `ui.scroll_into_view`, `ui.scroll_to_row`, `ui.lock_pointer` and measure (`ui.bounds`, `ui.count`, `ui.mounted`, followed as elements mount and go). A headless interface keeps a clock of its own, moved by `ui.wait`.
