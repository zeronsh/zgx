---
section: added
---
- **Children seen from their parent's perspective** (zgx, zgx-script, Odin, zgx-dom): Luau's `child_perspective = 300` and `perspective_origin = { 0.5, 0.5 }` (Odin `ui.child_perspective`, `ui.perspective_origin`) are CSS's `perspective` property and `perspective-origin`: each child's tilt (`rotate_x`, `rotate_y`) is seen from that eye, from where the child sits in its parent, so a row of cards tilted alike shows each turned to the eye differently, as Chrome draws it. A child's hidden back (`backface_visibility = "hidden"`) is decided from that eye too.
- **Fixed:** a layer tilted far enough that its plane runs behind the eye (past a quarter turn, seen from beside it) no longer disappears on the GPU, and a tilted layer whose corners land on screen only once divided by their depth is no longer clipped away.
