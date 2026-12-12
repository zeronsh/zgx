---
section: added
---
- **A Wayland input method hears that a field's spelling is checked** (zgx-desktop): an editor with `spellcheck` or `autocorrect` sends text-input-v3's spellcheck content hint with its purpose, as Chrome's text fields do, so an input method or on-screen keyboard can check and correct as well. A password's purpose carries `hidden_text` and `sensitive_data`, as Chrome and GTK send.
