---
section: fixed
---
- **Borders at 1.25x, 1.5x and 1.75x end on device pixels** (zgx-gpu): a ring's side widths are packed in 16ths of a point, which can't hold a device-pixel width such as 0.8 pt at 1.25x, so the inner edge landed a fraction of a pixel off and blended a row. A side within the packing's rounding of whole device pixels is now drawn on them, as Chrome draws its floored border widths.
