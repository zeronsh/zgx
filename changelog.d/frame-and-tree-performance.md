---
section: performance
---
- Tree navigation looks up rows by ID. Opening or closing a branch updates that branch, and accessibility updates touch only mounted rows.
- Frames can reuse draw data under backdrop blur and rerun filters where the damage reaches them.
- Independent 3D views can share a submission with the window. Small Vulkan submissions keep their command and semaphore lists inline.
- Wayland applies pending scroll input before it paints the frame the compositor just granted.
