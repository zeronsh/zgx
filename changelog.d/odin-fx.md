---
section: added
---
- **Odin: zgx-fx's effects** (`bindings/odin`, zgx-c `zgx_fx_new`): `ui.fx_make(name, preset, {param, value, …})` makes a ready-made effect (glows, ripples, lenses, fills and more) by the names Luau's `require("fx")` uses, and `ui.fx(effect)` draws it on an element; `ui.fx_fire` fires a one-shot's shots, `ui.release_fx` lets it go. What moves steps on the frame clock with no app code, only while its element shows.
