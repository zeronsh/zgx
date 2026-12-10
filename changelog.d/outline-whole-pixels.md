---
section: changed
---
- **Outlines lie on whole device pixels, as Chrome's do** (zgx): with a pixel scale set, a box's outline width rounds as its border widths do (under a device pixel is one, any other floored) and its offset is cut to whole device pixels toward none (under one is one, as Blink's `ConvertOutlineOffset`), as its kind is given; a new scale rounds again from what it was given, and `Scene::kind` reads them rounded. A 1.5 point outline 2.5 out at 1x was a pixel and a half, its edge half covered; it is one solid pixel 2 out, as Chrome draws it. Without a pixel scale outlines stay exact. Against Chrome 157 (`chrome_parity` `outlines`): mean error 1.87 → 0.10 at 1x (noise floor 0.16), 0.05 at 2x as before.
