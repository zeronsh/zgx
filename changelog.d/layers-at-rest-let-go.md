---
section: fixed
---
- **Layers that don't show give their textures back at rest** (zgx-gpu, zgx-desktop): a layer scrolled out of its list, clipped out or moved out of the window kept its texture for as long as the window lived; the idle trim now lets it go (`GpuRenderer::trim_layers`), and it draws again when it shows.
