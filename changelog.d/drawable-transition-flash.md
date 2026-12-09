---
section: fixed
---
- **Switching from plain tiles to `CAMetalLayer` drawables no longer flashes an older or blank frame on macOS** (zgx-gpu): `plain -> drawable` transitions now wait for GPU completion and present the first drawable with `presentsWithTransaction` inside the same `CATransaction` that unhides the `CAMetalLayer` and hides plain tiles (for both direct Metal and wgpu frames), hiding the drawable layer clears its previous `contents` so a stale frame can never reappear, direct Metal frames left pending for transactional presentation (such as moving GPU view planes) now wait for GPU completion instead of skipping `finish_direct()`, and steady-state drawable frames immediately restore zero-wait async presentation.
