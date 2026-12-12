---
section: added
---
- **Odin: styles made once** (`ui.style_of`, `ui.style_free`; C's `zgx_style_new`, `zgx_style_free`): the styles rows that look alike share, made once and given to each row as where its styles start, its own applied over them. A list's rows no longer write and read every shared property again.
