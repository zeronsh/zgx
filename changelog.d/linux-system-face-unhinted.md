---
section: changed
---
- **On Linux, a system font's text is unhinted above 1x, as Chrome draws it** (zgx-text, zgx-gpu): a face fontconfig found (`SYSTEM_FACE`) keeps its hinting at 1x and drops it at every larger scale. A font the app loads keeps the slight hinting Chrome gives a web font at every scale. Chrome parity's line_height_system (DejaVu Sans) goes from 1.88 and 1.65 to 0.57 and 0.45 at 1.5x and 2x.
