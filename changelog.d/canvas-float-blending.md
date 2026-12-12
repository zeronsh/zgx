---
section: fixed
---
- **Translucent gradients and images blend to the nearest level, as Chrome's GPU does**: rasterized backgrounds and canvases blend in floats. tiny-skia's 8-bit pipeline rounded a translucent gradient's blend a level off, so gradients over a colour came out a shade light. The float pipeline measured as fast or faster on arm64 and x86.
