---
section: added
---
- **Every Rust style in scripts and Odin** (zgx-script, `bindings/odin`):
  - New styles: `outline_inner` and `outline_inner_color`, a ring inside the outline as Windows draws keyboard focus; `fade_insets` and `fade_insets_x`, where edge fades end; `clip_inset_percent`, a clip in percent of the node's own size. In Odin: `ui.outline_inner(2)`, `ui.fade_insets(4, 6)`, `ui.clip_inset_percent(0, 0, 50, 0)`.
  - `font` takes a list, `"Inter, Noto Sans, sans"`, trying the rest before the platform's fallback, and `line_height = "normal"` gives the font's own spacing back.
  - Odin's sizes take CSS's math as scripts' do (`ui.w("calc(100% - 24px)")`, `ui.max_w("min(320px, 100%)")`), its margins `"auto"` (`ui.mx("auto")`), `ui.font` a family's name, and `ui.wrap("balance")` balances lines.
  - `odin_parity` lists every `Styled` method, each mapped to the Odin style that does it.
