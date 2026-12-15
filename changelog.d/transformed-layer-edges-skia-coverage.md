---
section: fixed
---
- A transformed layer's edges (in perspective, turned in 3D, scaled or skewed) cover the pixels they cross as Skia covers a quad's: by each pixel's distance from the nearest edge, in device pixels, plus half. Its texture is read clamped to what it painted, as Chrome's render pass is. A far edge in perspective was covered by a third of what it reaches.
