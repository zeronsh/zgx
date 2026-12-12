---
section: fixed
---
- **zgx-dom sets text in the faces and language the view names** (zgx, zgx-dom): `font_fallbacks` follow the family in `font-family`, each inherited on its own as on the desktop (a custom property each), and a Canvas 2D text's font names them too. `lang` is the element's `lang`, so Chrome picks Han faces by it and assistive technology reads in it. Both were dropped: Hebrew and Arabic took Chrome's default fallback face where the view named its own. In `scripts/parity/dom.py`, `text_rtl` fell from 5.9 to 0.00 (of 255), `text_bidi` from 2.2 to 0.00 and `text_cjk` from 0.10 to 0.00, at 1x, 1.25x and 2x.
