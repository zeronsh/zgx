---
section: fixed
---
- **Images spaced out (`space`) end each tile as Chrome does**: when a tile and its gap aren't a whole number of device pixels, the tile is drawn into a bitmap of whole pixels and repeated, as Skia's picture shader draws it for Blink. So a tile's last pixel is partly covered, as Chrome's is, and its edge doesn't bleed or stop short. At 1x, the 340-point `space no-repeat` row of `paint_bg_layers` differs from Chrome by about a third of what it did.
