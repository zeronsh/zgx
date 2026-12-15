---
section: fixed
---
- **SVG circles, ellipses, rects and lines are covered as Chrome covers them** (zgx-gpu): Chrome draws these as shapes of its own, each pixel covered by its centre's distance to the edge. zgx did the same through tiny-skia's supersampling, which put a horizontal edge up to an eighth of a pixel's coverage off. Chrome parity on macOS, mean at 1x/1.5x/2x: svg_view_box 0.21/0.13/0.10 to 0.02/0.01/0.01, svg_transforms 0.21/0.18/0.09 to 0.02/0.01/0.00, svg_icon_sizes 0.95/0.22/0.46 to 0.25/0.06/0.07, svg_current_color 0.22 to 0.03 at 1x, svg_opacity 0.17 to 0.07, svg_patterns 0.86/1.00/0.34 to 0.28/0.77/0.21; all SVG scenes 0.25/0.20/0.12 to 0.10/0.11/0.06.
