---
section: added
---
- **Long markdown landing whole parses over frames in Odin** (zgx-c, `bindings/odin`), as Luau's `ui.markdown { key, lazy, first }` does: `ui.markdown_parse_lazy` gives a parser's blocks at once, each but the last `.Pending` (with its `hint`, `lines` and bytes, to stand in at about its size), and `ui.markdown_parse_pending` parses about a frame's share of them, block `first` before the others, then from the end back, saying whether any are left. C: `zgx_markdown_parser_set_lazy` and `zgx_markdown_parser_step`.
