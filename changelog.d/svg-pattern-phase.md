---
section: fixed
---
- **An SVG pattern is drawn at its own fractional phase and sampled bilinearly, as Chrome draws it** (zgx-gpu): a tile at `x="3"` at 1.5x had snapped a pixel over (`svg_patterns` 1.85 to 0.94 mean off Chrome at 1.5x).
