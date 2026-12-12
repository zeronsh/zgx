---
section: fixed
---
- **zgx-dom falls back to sans faces, as zgx does** (zgx, zgx-dom): a text's family and fallbacks now end in `sans-serif` alone, where `system-ui` came first. zgx takes what a family lacks from the platform's sans substitutes (Core Text's from the face on macOS, fontconfig's sans-serif order on Linux), which are the browser's sans-serif (Helvetica in Chrome on macOS), not the system interface face. Against reference pages that end a named family in sans-serif, `text_scripts_mixed` fell from 3.1 to 0.00 (of 255) at 1x, 1.25x and 2x. `scripts/parity/dom.py` draws zgx-dom's pages in desktop Chrome's generic families on macOS, as `run.py` draws the reference pages.
