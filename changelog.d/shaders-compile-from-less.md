---
section: performance
---
- **The renderer's shaders compile from less at an app's start** (zgx-gpu): its WGSL reaches the shader compiler without its comments and blank lines (stripped as zgx-gpu builds, the files unchanged), and the quad shader works out its fades, corner distance and box sides with fewer expressions. Every module the renderer compiles parses and validates in 2–4% fewer instructions.
