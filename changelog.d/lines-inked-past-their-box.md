---
section: fixed
---
- **Lines whose ink reaches past their box at a clip's edge draw as one**: an editor's or a list's lines running past a clipping box share its draw when a glyph's ink overhangs its line only where the clip cuts it anyway (Segoe UI's "4" at the left edge on Windows, a serif's "j"), as lines whose ink stays inside their boxes did. Each such line took a draw of its own.
