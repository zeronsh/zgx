---
section: added
---
- **Pictures decode in a page as on the desktop** (`zgx-decode`): zgx-gpu's image decoding and SVG rasterization are a crate of their own, with no GPU (`zgx_gpu::assets` re-exports it, its errors converting to `GpuError`), so a page decodes with the same code. Odin's `ui.decode_image` and a headless interface's clipboard PNG decode in a page (PNG, JPEG, GIF and WebP), and zgx-script's browser build decodes with it in place of its stub, which failed every picture. CI's headless Chrome smoke checks a PNG's size and straight RGBA pixels from Odin.
