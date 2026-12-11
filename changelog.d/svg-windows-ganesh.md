---
section: fixed
---
- **SVG paths on Windows are covered as Chrome on Windows covers them** (zgx-gpu): Chrome's Ganesh there draws onto a target that isn't multisampled, so its paths go through an 8-sample atlas (strokes too, as their outlines), a stroke under a pixel wide is a hairline scaled by its width, a stroked rect is Ganesh's stroked rect, and a butt-capped circle dashed one on, one off is covered analytically. Chrome parity's SVG scenes against Chrome on Windows (CI's WARP), mean at 1x/1.5x/2x: 0.47/0.34/0.23 to 0.19/0.15/0.11; svg_dashes 1.80 to 0.16, svg_caps_joins 0.80 to 0.03, svg_thin_strokes 0.93 to 0.20 at 1x.
