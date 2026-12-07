---
section: added
---
- **Odin: computed values and callbacks with data** (`bindings/odin`, zgx-c):
  - `ui.computed(proc)` is a state holding what the proc returns, as Luau's `ui.computed` is. The proc runs again only when a state it read changes, and its value is current as soon as that state is set. It's a state like any other, shown in texts, picked by variants and used as a list's count. Procs return `int`, `f64` or `bool`, and may take a pointer of the app's (`ui.computed(total, &cart)`). `ui.release_computed` stops one.
  - Handlers take a pointer of their own type: `ui.on_click(more, &cart)`.
  - A list's `data` reaches its `row` and `key` procs through `ui.Row.data`. `key` takes a `ui.Row`, as `row` does.
  - The C interface (ABI 4) gives every function it calls the two words it was given (`zgx_row`, `zgx_keys` and `zgx_keyed_row` gain `user`), and adds `zgx_computed_{int,num,bool}_new` and `zgx_computed_release`.
