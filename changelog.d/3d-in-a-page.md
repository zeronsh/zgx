---
section: added
---
- **3D in a page, through WebGPU.** With zgx-dom's `webgpu` feature, a `gpu_view` (a zgx-3d world, a painter's own wgpu drawing) mounts as a `<canvas>` filling its box and draws through the browser's WebGPU, at the box's size and the screen's pixel ratio, when the view asks, its box resizes, or while it animates. One device serves the page; a browser without WebGPU leaves the views empty and says so. zgx-dom's `scene3d` adds Luau's `ui.scene3d`. For Odin, 3D is opt-in for a page (`ZGX_C_WEB_FEATURES=video,scene3d bindings/odin/build.sh --web`), with models and environments loaded from the app's files at the page's next turn. Headless Chrome needs `--enable-unsafe-webgpu`, and with no GPU `--use-angle=swiftshader`.
