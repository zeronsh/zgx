---
section: fixed
---
- Layered backgrounds (`bg_layers`, CSS `background-clip`) on a box between device pixels are cut as Blink cuts them: each clip box laid out from the box as laid out, then each edge on its nearest pixel, rather than laid from the box as snapped. A row or column of tiles laid once across it (`repeat-x`, `repeat-y`) reaches the pixel nearest its end, as Blink's pattern fills its snapped rect. At 1.25x a content box ending at 127.5 pixels now ends at 128, as Chrome's does, not with a half-covered row.
