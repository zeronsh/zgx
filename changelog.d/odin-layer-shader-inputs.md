---
section: added
---
Odin: `layer_shader(source, Layer_Shader_Options{fps, passes, images, geometry})` gives a layer shader what Luau's `ui.layer_shader(source, opts)` does: passes drawn into textures of their own (`Shader_Pass`: size or scale, `Rgba16_Float`, feedback, steps, once), pictures read by name, and the rounded boxes of the nodes a `geometry` style tags. C: `zgx_layer_shader_with`.
