---
section: fixed
---
- **A box moved in depth rasterizes at the scale it shows at, as Chrome's layer does** (zgx-gpu): a box a CSS transform moves in depth with nothing of perspective left once flattened (`translateZ`, `scale3d`) rasterizes as Chrome's composited layer does: at the scale it shows at, smaller as well as larger, its texels counted from its own corner rather than put on the window's pixels. Turned out of the plane or in perspective it keeps its own scale, as Chrome's does. `Scene::composited_in_depth` says whether a CSS transform has depth.
