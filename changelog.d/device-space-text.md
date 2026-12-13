---
section: fixed
---
- **Turned and unevenly scaled text draws as Chrome draws it** (zgx-gpu): a still view turned, skewed or scaled unevenly (`rotate`, `skew`, `scale_xy`, `transform`) now draws its plain text in device space, each glyph's outline taken through the transform onto the window's pixels, as Chrome's direct masks are, rather than drawn upright into its layer and resampled with it (soft, its stems doubled across two pixels). Its boxes and borders stay in the layer. While the transform moves, its text stays in the layer as before, and comes out again once it holds still; so does text that something in the view paints over.
