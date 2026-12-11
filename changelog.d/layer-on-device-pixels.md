---
section: fixed
---
- **A filtered, masked or clipped box between device pixels composites on them** (zgx-gpu): a layer at the device's scale counted its texels from its box's corner as layout put it (a box 10 points in lies at 12.5 device pixels at 1.25x), not as the walk paints it (13), so every edge of a box drawn through a layer (a colour filter, a mask, a clip shape) was resampled half a pixel off and blended a row at 1.25x and 1.75x. Its grid now counts from the painted corner.
