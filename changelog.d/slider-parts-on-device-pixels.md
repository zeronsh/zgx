---
section: fixed
---
- **A slider's rail, fill and thumb height lie on the device pixels Chrome paints a range input's on** (zgx): layout places them, half a thumb in from each end and centred, so the scene puts each edge on its nearest device pixel as Blink does. They were translated from the slider's box as snapped, so at 1.25x the rail and thumb sat a pixel off Chrome's and the fill began a row below its rail. Against Chrome's range input drawn in zgx's design (`controls_range`), the mean difference at 1.25x fell from 0.90 to 0.26, unchanged at 1x and 2x (0.00). The value still moves the thumb along by a translation, with no layout, so the thumb's left and right edges can still sit a fraction of a pixel from Chrome's.
