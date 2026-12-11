---
section: added
---
- **An Odin app is tested in headless Chrome** (`bindings/odin/tests/web`, `scripts/odin_web_smoke.py`, CI's linux-wasm): built for a page, it shows its text, converts f16 both ways through Odin's runtime helpers (which compiler_builtins also defines, with other signatures: the link must take Odin's), and counts a press of its button.
