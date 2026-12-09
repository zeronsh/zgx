---
section: changed
---
- **A small box's shadow is its rounded box blurred too** (zgx-gpu, zgx-desktop): a button's, a chip's or an avatar's shadow, too small beside its blur for one corner's tile, now matches Chrome's within a level as large boxes' do.
  - Its tile is the box's own, made once per size, corner radii and blur: each corner's texels hold the whole box's cover, every side's blur less every corner's notch, read as any shadow tile is (no shader or pipeline of its own).
  - zgx-desktop's software raster works out the same cover from a tile of the corners' notches.
