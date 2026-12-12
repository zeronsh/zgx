---
section: added
---
- **Stills in a page.** `render_still_then` and `write_still_png_then` (zgx-c's `zgx_video_render_still_then` and `zgx_video_still_write_png_then`) draw a composition's frame and write it as a PNG, telling `done` rather than returning: on the desktop before they return, in a page (`video-render`) once drawn through WebGPU or written where the page may write. A still's pixels and its release work in a page too.
