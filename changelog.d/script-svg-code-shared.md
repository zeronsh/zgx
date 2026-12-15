---
section: performance
---
- **An icon drawn from SVG text is read once for each text** (zgx-script): `ui.svg { code = ICON }` reuses the source it made lately for the same text (eight kept) instead of copying the text into a new string and formatting it again, about 1,700 instructions less for each icon a row shows. The `library-scroll` gate cell (five icons a row) takes 0.57% fewer instructions, `library-scroll-lazy` 0.47%, `transcript-scroll` 0.17%.
