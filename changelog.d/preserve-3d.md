---
section: added
---
- **Children kept in 3D** (zgx, zgx-script, Odin, zgx-dom): Luau's `transform_style = "preserve-3d"` (Odin `ui.transform_style("preserve-3d")`) is CSS's `transform-style`: a box's children's tilts compose with its own (and its parent's `child_perspective`) in 4×4 matrices, as one scene, rather than drawn flat on it, and they paint and hit from the farthest by their centres. Two faces back to back, each with its back hidden, make a card that flips as it turns. Chrome's splitting of planes that cross is not done: a child standing through its parent's plane shows whole.
