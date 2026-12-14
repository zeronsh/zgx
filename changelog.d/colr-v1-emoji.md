---
section: fixed
---
- **COLRv1 colour glyphs are painted from their paint graphs, as Chrome paints them** (zgx-text): gradients (linear, radial, sweep), transforms, clips and blend modes, in the font's first palette. Segoe UI Emoji, every emoji on Windows, keeps flat COLRv0 layers beside its COLRv1 ones for older renderers, and zgx drew those flat layers where Chrome draws the gradients.
