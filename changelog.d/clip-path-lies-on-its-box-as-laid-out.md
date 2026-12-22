---
section: changed
---
- **A clip path lies on its box as laid out at fractional scales** (zgx): a `css_clip_path` shape is placed from the box's corner as laid out, not from the whole pixel its background snaps to, as Chrome keeps the clip's reference box. At 1.25x a box 10 points in cut 25 points further now ends at pixel 43.75, not 44.25: Chrome parity's clip scenes at 1.25x fall from 1.05 to 0.16 (clip_shapes), 0.35 to 0.06 (clip_boxes) and 0.11 to 0.02 (clip_past_the_box), under Chrome's own floor. Masks made for a clip path are kept per sub-pixel offset as well as size and scale.
