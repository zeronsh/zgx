---
section: changed
---
- **Text and node collections are as small in every build**: zgx, zgx-text and zgx-script ask for smallvec's `union` themselves, so a small vector keeps its inline items and its heap pointer in one place in every build. Only builds linking wgpu had it, through wgpu-hal: elsewhere (the web build, zgx-text alone) every one was tagged, 8 bytes larger, and each text's prepared layout (`Compact`) was 72 bytes, not 64. Desktop builds are unchanged; zgx-text now refuses to compile should a compact grow.
