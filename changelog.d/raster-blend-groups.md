---
section: fixed
---
- **The software raster mixes a blend inside a group with what the group holds** (zgx-desktop): it draws a layer over black and white mattes to recover its coverage, and a blended item in it mixed with the mattes, so a blend alone in `isolated(true)` came out as neither its colour nor its mix. A layer holding a blend now draws its mattes in step, each blended item reading the other's pixels for the layer's alpha under it, and mixes as the spec does over a translucent backdrop, as the GPU's layers do.
