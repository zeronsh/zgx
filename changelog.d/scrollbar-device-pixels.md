---
section: fixed
---
- **zgx's own scrollbar thumb lands on whole device pixels** (zgx): at a fractional scale its thumb is placed and sized as Blink lays out macOS's overlay scrollbar, in whole device pixels from its view's edges (its length the view's share rounded, its position truncated, its gaps and ends each rounded), so its edges are sharp where they were smeared across a pixel, and it sits where Chrome's does.
