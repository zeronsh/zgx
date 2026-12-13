---
section: fixed
---
- **Colour emoji from bitmap strikes sit where Chrome draws them on Linux** (zgx-text): a strike's bitmap (Noto Color Emoji's) is scaled as Skia scales it there. Its bearing and size stay fractional and the pen's subpixel place is added. A pixel is drawn where its centre falls in that rect, sampled bilinearly from the nearest mipmap level. Before, it was scaled to whole pixels with its bearing truncated, so emoji sat up to a pixel left of and below Chrome's.
