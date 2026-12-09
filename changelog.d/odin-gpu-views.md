---
section: added
---
- **GPU views painted natively, from C and Odin** (`zgx_gpu_view_new`, `ui.gpu_view_new` and `ui.gpu_view`; `zgx_gpu::native_view` in Rust): an app's own Metal, Vulkan or Direct3D 12 commands into a texture zgx composites as an image, given the renderer's device, queue and texture as handles. The painter submits on zgx's queue before it returns, so no fence is the app's. What it makes with the device retires while the device lives: before a frame on another device, when the view is released, and when the renderer that last painted it goes. GL paints nothing, and says so (`docs/gpu-views.md`).
