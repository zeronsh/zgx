---
section: performance
---
- **Live scrolls on macOS skip no frames again** (zgx-gpu): a wheel, trackpad or fling scroll presents through `CAMetalLayer` drawables by default again, not tiles. On screen (`scripts/macos_scroll_probe.py`, M5 at 120 Hz) tiles missed 50 refreshes in a 10 s scroll against drawables' 8, and each missed refresh is a frame skipped on screen. `ZGX_SCROLL_DRAWABLES=0` selects tiles, which show a frame about 12 ms sooner.
