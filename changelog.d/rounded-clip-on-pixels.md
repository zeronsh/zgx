---
section: fixed
---
- **A rounded clip lies on the device pixels its box does** (zgx): a box clipping its overflow with rounded corners between device pixels clipped its children to a rounded box where layout left it, while the box itself painted on whole pixels. It now clips to its box's pixel-snapped rounded border, its radii kept, as Chrome does. A clip inset's rounded box (CSS `clip-path: inset(… round r)`) is a path's clip and stays where it lies, as Chrome draws a path.
