---
section: fixed
---
- **An Odin or C span's styles follow their states** (zgx-script, `bindings/odin`): inside `ui.span`, `ui.color`, `ui.bg`, `ui.text_size`, `ui.weight`, `ui.line_height`, `ui.rounded`, the paddings, `ui.bold`, `ui.italic`, `ui.underline` and `ui.underline_offset` given a state, and `ui.reactive_style`, now remake their paragraph as the state changes, as a Luau span's do. They were read as nothing: the span kept its own or the paragraph's style. A span given only values pays nothing more.
