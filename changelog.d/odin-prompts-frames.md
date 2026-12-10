---
section: added
---
- **Odin: native prompts and frame measures**: `ui.prompt({title, description, level, buttons}, done)` shows the platform's alert over a window (C: `zgx_prompt`), and `ui.measure_frames(action, done)` / `ui.begin_frames` and `ui.finish_frames` say how smoothly frames came after an action or over a gesture, as Luau's `ui.frames` does (C: `zgx_frames_begin`, `_finish`, `_free`). The reactive and platform parity rows are closed: the rest are Luau's tasks, host bridges and script conveniences, each with what an Odin app does instead.
