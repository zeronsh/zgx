---
section: changed
---
- zgx's own scrollbar (macOS's, and any view's with `platform: false`) is drawn as Chrome draws macOS's overlay scrollbar: its thumb 7 across, 2 from the edge, running 2 short of each end, as long as the view's share of it less those and at least 22; the light theme's thumb is black at half (active at 65%). A view's own `ends` keep the thumb the share of the track between them.
