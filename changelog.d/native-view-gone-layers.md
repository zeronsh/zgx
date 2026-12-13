---
section: fixed
---
- **What was drawn over a native view stays when the view goes** (zgx-gpu, zgx-desktop): a layer partly over it (an isolated or fading panel) kept the texture made without that part, which then showed nowhere. `GpuRenderer::clear_plane` takes the empty split.
