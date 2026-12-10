---
section: added
---
- **A background image lies where `bg_position` puts it, at the size `bg_size` gives it, on whole pixels as Chrome draws it** (zgx, zgx-script, Odin): CSS's `background-position` percentages (fractions of the room to spare, centred by default) and `background-size` lengths in place of the fit's size, on the GPU and the CPU raster; its origin snaps to the nearest device pixel and its size from there, as Blink snaps a background's dest rect (a contained image a fraction of a pixel off was resampled). `Background::Image` gains a `layout` field (`BackgroundLayout`): a literal of it names one, `layout: Default::default()` for the look it had.
