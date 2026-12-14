---
section: fixed
---
- **Synthetic bold of synthetic italic is emboldened after its slant, as Chrome draws it** (cosmic-text): Skia strokes the outline its scaler gives, which is already slanted, so a slanted stem grows by the full stroke across it. zgx emboldened first and then slanted, which narrowed the stems' growth and moved their corners. On Linux, Chrome parity's text_synthetic (bold and bold italic of a one-weight face) goes from 0.65, 0.56 and 0.54 to 0.15, 0.12 and 0.09 at 1x, 1.5x and 2x. On macOS, the outline drawn through `Render` is unchanged.
