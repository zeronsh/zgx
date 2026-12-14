---
section: fixed
---
- **A colour emoji drawn smaller on Linux is scaled from Chrome's mipmap level** (zgx-gpu): Skia takes log2 of the downscale less half a level, rounded; zgx rounded it without the half, so Noto Color Emoji at 16 and 32 device pixels came from a level one smaller than Chrome's and was blurrier. Linux parity's text_emoji goes from 0.95 to 0.11 at 1x and from 0.55 to 0.05 at 2x.
