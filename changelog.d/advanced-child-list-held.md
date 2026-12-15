---
section: performance
---
- **A flex or grid container lays out again without copying its children's list** (zgx): it holds each child with its taffy leaf, taken and put back while the order stays, not two lists copied on every layout. A dragged split view lays out in 0.67% fewer instructions, a playing video in 0.34% fewer.
