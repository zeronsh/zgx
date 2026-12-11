---
section: fixed
---
- **An SVG's `vector-effect: non-scaling-stroke` keeps its stroke's width under any transform** (zgx-gpu): a stroke so marked is drawn in its document's viewport lengths (width, dashes and offset), as Chrome draws it, instead of scaling, rotating and skewing with its group. SVG now draws with zgx's forks `zgx-usvg` and `zgx-resvg` (0.51.0; `vendor/usvg`, `vendor/resvg`). Chrome parity, svg_non_scaling: 4.32 → 0.62 mean at 1x, 4.16 → 0.27 at 2x.
