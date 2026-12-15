---
section: changed
---
- **On Linux, a system font's text is unhinted above 1x, as Chrome draws it** (zgx-text, zgx-gpu): a face fontconfig found by its family (`SYSTEM_FACE`) keeps its hinting at 1x and drops it at every larger scale. A font the app loads keeps the slight hinting Chrome gives a web font at every scale, as does a face the fallback finds for characters the text's own face and the system's lack (`CacheKeyFlags::FALLBACK`: Chrome takes it from its file, with a web font's style). At 1.5x Chrome parity's text_weights_system goes from 4.51 to 0.07, text_sizes_system from 2.62 to 0.05, line_height_system (DejaVu Sans) from 1.74 to 0.03 and text_cjk (Droid Sans Fallback) from 1.40 to 1.17.
