---
section: added
---
- **Owners wrap an element, and a subtree moves under its key instead of being built again** (zgx, zgx-script, zgx-c): `ui.contribute { target, wrap = function(el) … end }`, `Composition::contribute` with `Placement::Wrap`, and `zgx_contribute`'s `ZGX_WRAP` (Odin's `.Wrap`, the element a node of kind `ORIGINAL`) put an element inside what a function makes of it; wraps stack by priority, and the element keeps its state as they come and go (unstable). `compose::portable(key, view)` mounts a subtree that moves, nodes and state kept, to the next mount of its key in the same frame. Script owners' entries reach Rust points and native trees, and native owners' reach script owners' elements.
