---
section: fixed
---
- **A field's line of normal height is its text's at the display's scale** (zgx): a single-line field centres its text, and sizes its caret, by the line its text node takes at the scene's pixel scale. That is Chrome's `line-height: normal` there, rounded in device pixels: 16 px Geist is 20.5 points at 2x, not 21. The editor laid its text out at the 1x line, so at 2x its text sat half a point above Chrome's and its caret was a device pixel taller. On macOS, Chrome parity's `field_caret` at 2x goes from 3.02 to 0.37, and `app_settings` at 1.25x from 0.52 to 0.25.
