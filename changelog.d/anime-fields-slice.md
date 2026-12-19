---
section: changed
---
- **`ui.Anime_Fields` is a slice of `ui.Anime_Field`, no longer a distinct one** (Odin): written as before (`ui.Anime_Fields{{"x", x}}`), and a `[]ui.Anime_Field` passes as it is. Odin builds a distinct slice's literal empty where its pointers are narrower than its `int` (`wasi_wasm64p32`, a plugin's).
