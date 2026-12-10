---
section: added
---
- **Image masks in the DOM target** (zgx, zgx-dom): `mask(image, size)` and image layers among `mask_layers` become CSS's `mask-image` as a PNG data URI, encoded once per image, sized and placed as on the GPU, where they were not drawn (`mask`) or written `none` (layers).
