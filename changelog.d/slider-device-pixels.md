---
section: fixed
---
- **A slider's thumb, rail and fill lie on the device pixels Chrome's range input puts them on** (zgx): at a fractional scale each edge of each part is rounded to its nearest device pixel where it is placed, as Blink snaps a box laid out between pixels. They were translated from a box already snapped, and drawn on the pixels whose centres they covered: at 1.25x the thumb lay a pixel right of Chrome's and a pixel narrower, and the rail and fill a pixel high. Moving the thumb still lays nothing out.
