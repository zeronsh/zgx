---
section: fixed
---
- **Repainting many layers in a frame no longer waits on the GPU between them** (zgx-gpu): each layer a frame repaints writes its vertices to a buffer of its own while the GPU reads the one before, instead of waiting for one of four. 128 translucent groups repainting every frame took 61 µs of CPU each, 51 of them waiting; now 12 µs (the frame's render call 8.0–9.1 ms → 1.8–2.4 ms on an M5). The extra buffers go at the next idle trim.
