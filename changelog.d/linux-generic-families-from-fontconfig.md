---
section: changed
---
- **On Linux, sans-serif, serif and monospace are the families fontconfig gives** (zgx-text): the first installed family fontconfig's aliases put in each generic (as Chrome and GTK pick), not cosmic-text's fixed Open Sans, DejaVu Serif and Noto Sans Mono. Where those weren't installed, text at a weight drew in any face of that weight (a Bookman, a CJK or a monospace face) rather than the nearest weight of the desktop's sans. A font cache read at launch keeps the generic families it was written with (it named cosmic-text's after the first launch). The font cache file is `system-fonts-v5`.
