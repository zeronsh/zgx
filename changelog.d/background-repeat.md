---
section: added
---
- **A background image tiles its box with `bg_repeat`** (zgx, zgx-script, Odin): CSS's `background-repeat` (`repeat`, `repeat_x`, `repeat_y`; `no_repeat` the default), from where `bg_position` puts it, as one quad sampled wrapping round (wgpu, Metal and Direct3D 11 each with a sampler or pipeline for it, made as the first draws) and tile by tile on the CPU raster; pixelated tiles too. A tiled way keeps the tile's place and size unsnapped, as Blink's pattern does.
