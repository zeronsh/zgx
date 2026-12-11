---
section: added
---
- **Odin: a 3D scene read back, cameras' matrices, textures from pixels, environments from numbers, and a model's box, cameras and lights** (`bindings/odin`, zgx-c), as zgx-3d gives them:
  - `ui.scene_object` reads an object's transform, material and visibility; `ui.scene_transmission`, `ui.scene_clearcoat`, `ui.scene_specular` and `ui.scene_map` read back its looks and maps (where each texture lies).
  - `ui.camera_matrices(camera, aspect)` gives a camera's view and projection as a scene draws them.
  - `ui.texture_from_pixels` makes a texture from RGBA bytes; `ui.environment_from_hdr`, `ui.environment_from_equirect` and `ui.environment_from_cube` light a scene from bytes or linear numbers.
  - `ui.model_bounds`, `ui.model_cameras` and `ui.model_lights` read a model's box and the cameras and lights it placed; `ui.triangles_bounds` boxes a mesh's own triangles.
  - The same in C (`zgx_embed.h`). `odin_parity` now lists every zgx-3d method, each mapped to its Odin proc or reason.
