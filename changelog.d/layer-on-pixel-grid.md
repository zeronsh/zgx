---
section: fixed
---
- **A faded or blurred group at a fractional scale keeps its edges sharp** (zgx-gpu): a layer drawn at the window's scale puts its texels on the window's pixels. Before, a group whose box started at half a device pixel (10 points at 1.25x) was resampled half a pixel off, so its edges were soft and a pixel wide. Chrome parity's group_opacity at 1.25x and 1.5x now matches it as closely as at 1x (0.79 and 0.30 → 0.10 mean), and filter_blur at 1.25x goes from 0.62 to 0.16.
