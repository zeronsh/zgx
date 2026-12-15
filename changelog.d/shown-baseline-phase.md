---
section: fixed
---
- **Text in a box shown smaller sits on Chrome's pixel at every scale** (zgx-gpu, zgx-text): its baseline, laid out at the window's scale and scaled with the box, is rounded once with the fraction of a pixel its top lies at, as Chrome places the glyphs, not rounded on its own. At 1.5x a label in a box scaled to 0.9 or 0.7 drew a pixel low (chrome_parity's scaled_down 0.40 → 0.06 at 1.5x, 0.23 → 0.08 at 1x).
