---
section: fixed
---
- **SVG paths are covered as Chrome's GPU raster covers them** (zgx-gpu): a path's fill and stroke now take their coverage from zgx-aaa, 4× multisampled where the path renderer Chrome picks samples (Metal's every path on macOS, Ganesh's path atlas elsewhere), with curves flattened and strokes tessellated as Skia's GPU backends do. A `circle`, an `ellipse`, a `rect` (rounded or not) and a lone stroked line keep their analytic coverage, as Chrome draws them as shapes of their own. Chrome parity on macOS, the SVG scenes' mean: 0.50, 0.36 and 0.23 to 0.31, 0.20 and 0.13 at 1x, 1.5x and 2x (stroke widths 0.37 to 0.01, caps and joins 0.67 to 0.03, fill rules 0.26 to 0.07, icons 1.55 to 0.95 at 1x).
