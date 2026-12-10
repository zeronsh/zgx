---
section: added
---
- **Odin: layout changes animate** (`bindings/odin`, zgx-script's native trees): `ui.layout(.Height | .Width | .Size | .Position)` eases an element's size or place to where a layout change puts it, as Luau's `layout` does, with `ui.layout_duration(ms)`, `ui.layout_ease(name)`, `ui.layout_enter(on)` and `ui.layout_clip(on)`; `ui.layout_id(name)` moves an element from where the last one with that id showed. The tracking runs in Rust on the app's animation engine, with no call into Odin per frame.
