---
section: fixed
---
- **A normal line height is Chrome's at every device scale** (zgx, zgx-text): a scene with a pixel scale rounds the font's ascent, descent and line gap to whole device pixels there, as Chrome lays text out at 2x, instead of doubling 1x's rounded pitch. This applies to text and to a rich paragraph's runs. 12 px Geist is 31 device pixels tall at 2x (was 32), 26 px is 67 (was 68, its text a device pixel lower than Chrome's), and SF at 16 px is 38 (was 36); 1x is unchanged. The parity harness's `line_height_normal`, `line_height_system`, `underline_*` and `line_through` scenes no longer differ from Chrome at 2x.
