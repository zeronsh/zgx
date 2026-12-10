---
section: fixed
---
- **Brightness, contrast and saturate past 1 filter the group** (zgx): as CSS does, a translucent part over another clamps with it rather than apart (`brightness(2)` over a half-covered chip drew 228, 167, 167 where Chrome draws 255, 190, 239). Such a view paints as a cached layer, filtered at its composite; at 1 or less it takes none, as before.
