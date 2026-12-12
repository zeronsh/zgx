---
section: fixed
---
- **A 3D scene's background shows its colour where there's no sRGB view** (zgx-3d): on GL, and in a page's canvas, the shader encodes what it draws, and now the background's clear is encoded too; it showed far too dark (`0x202020` as `0x040404`).
