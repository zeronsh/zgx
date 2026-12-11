---
section: added
---
- **Odin: a drawing kept as a bitmap, and every app crate listed whole** (`bindings/odin`, zgx-c):
  - `ui.render_canvas_bitmap(draw, opts)` makes a canvas drawing into a bitmap with no window, as zgx-gpu's `canvas::picture` does, to show in an image or draw again (`ui.render_canvas` makes a file). In C: `zgx_render_canvas_bitmap`.
  - `odin_parity` now lists every app crate whole: zgx-gpu's `canvas` and `svg` modules join the rest, and every method of every crate apps use beside zgx maps to its Odin proc or a reason.
