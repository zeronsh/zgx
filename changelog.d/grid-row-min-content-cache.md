---
section: fixed
---
- **Grid rows and squeezed flex items no longer keep min-content one-word-per-line heights** (zgx, zgx-taffy): `Cache::get` in vendored `zgx-taffy` previously reused a `MinContent` or `Definite` measurement when a later pass pinned the item's width to `Some(cached.width)`. For wrapping text whose column or flex width settled on its longest unbreakable word or `min_w`, that returned the one-word-per-line min-content height as the row height, leaving large blank vertical gaps inside tables and grids. `Cache::get` now only reuses an unknown-size cache entry for a pinned dimension when that entry was measured under `AvailableSpace::MaxContent`.
