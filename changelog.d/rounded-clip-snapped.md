---
section: fixed
---
- **A rounded clip is cut about its box as painted** (zgx): with a pixel scale, a box that layout put between device pixels paints on whole pixels, and now its rounded clip (`clip` with a radius) does too. A circle at 210.5 clipped what it holds half a pixel short of its own fill's right and bottom edges, as Chrome's doesn't. The common walk is unchanged; only frames that snap take the walk that does this.
