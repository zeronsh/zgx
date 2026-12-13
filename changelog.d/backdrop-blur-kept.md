---
section: performance
---
- **A backdrop blur is not redone while nothing beneath it changes**: typing on a frosted field, or any change drawn only over the glass, used to run the blur's three passes again every frame over the same backdrop. The GPU renderer (Metal, wgpu and Direct3D 11) now keeps what it last blurred and mixes that over the target when the frame's backdrop, the draws beneath it and the blur's plan are the same and nothing was written to the blur atlas since. On an M5 at 2x, typing on a glass field takes 17 µs of CPU and 28 µs of GPU a frame instead of 48 and 133 (medians of 5 runs). Scrolling under the glass costs the same as before.
