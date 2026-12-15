---
section: performance
---
- **An overlay lays out again without making its grid tracks anew** (zgx): the one track each way an overlay stacks its children in is made once and kept with its layout, not made (four small allocations) and compared on every layout. A playing video lays out in 0.11% fewer instructions, a dragged split view in 0.10% fewer.
