---
section: added
---
- **`ui.render_canvas` makes its picture in a page, in Luau and in Odin**: the page's Canvas 2D paints the drawing on a canvas no one sees, as it shows a `ui.canvas`, and reads it back at once, so it returns as on the desktop (it was an error there). Its PNG, JPEG or lossless WebP is written by the desktop's encoders, now zgx-decode's (`zgx_gpu::canvas::{png, jpeg, webp}` call them), so the same pixels make the same file on both. A `Platform` gives pictures through a new defaulted method, `picture`, which zgx-dom's page implements. CI's headless-Chrome smoke renders a drawing from a point of its own and decodes it back.
