---
section: performance
---
- **A text's string is copied where it lies** (zgx-script): `ui.text { "Title", ... }` and `ui.markdown_view` copy their string content straight from the table being read, instead of taking a reference to it, borrowing its bytes twice and dropping the reference, about 600 instructions less a text. Its template or literal reading is unchanged. The `mount` gate cell takes 1.06% fewer instructions, `micro-state-luau` 1.35%, `micro-vscroll-variable-luau` 0.93%, `library-scroll` 0.42%, `script-update` 0.33%.
