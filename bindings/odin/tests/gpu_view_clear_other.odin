#+build !darwin
package zgx_test

import ui "lib:zgx"

// Off macOS the tests check what the painter is told; zgx-gpu's own tests
// (native_views) clear with Vulkan and Direct3D 12 and read the pixels.
gpu_clear :: proc(f: ^ui.Gpu_Frame, red, green, blue: f64) -> bool {return false}
