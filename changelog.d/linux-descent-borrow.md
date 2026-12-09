---
section: changed
---
- **On Linux above 1x, a system font's line sits a device pixel higher where its descent rounds down, as Chrome's does** (zgx-text, zgx-gpu): Blink moves a pixel of such a font's ascent to its descent where the font has subpixel positioning, which on Linux every font fontconfig gives it has above 1x and no page's own (`@font-face`) font has. zgx now does the same for faces loaded from the system, not for fonts an app installs. The line is as tall as before. In Chrome's parity harness on Linux at 2x, `line_height_system` (DejaVu Sans) went from 3 of 6 baselines a pixel off to none.
