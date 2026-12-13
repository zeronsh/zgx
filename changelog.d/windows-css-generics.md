---
section: changed
---
- **On Windows CSS's generic families are Chrome's there** (zgx-text): monospace text is drawn in Courier New (it was Cascadia Mono, or Consolas), and serif stays Times New Roman. zgx's sans-serif, the interface face (CSS's `system-ui`), stays Segoe UI. Characters a named family lacks take CSS's `sans-serif` next, Arial, before the platform's fallback, as a page writing `font-family: X, sans-serif` has them in Chrome: Hebrew after Geist is now Arial's, where it was Segoe UI's and 4 px wider at 14 px.
