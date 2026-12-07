---
section: performance
---
- **Shaders compile faster at an app's start** (zgx-gpu): the renderer's WGSL reaches naga with its vector types as their aliases (`vec4f`) and its float literals typed (`0.5f`), so naga no longer converts abstract literals, near a third of its parse. Every module the renderer compiles costs naga less; shaders draw the same.
