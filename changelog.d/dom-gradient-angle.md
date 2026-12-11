---
section: fixed
---
- **Gradients on the web point where they do natively** (zgx-dom): `bg_gradient`'s angle (radians clockwise from left to right) was written to CSS as degrees, so a left-to-right gradient ran top to bottom. It now becomes `linear-gradient((angle in degrees + 90)deg, …)`. `scripts/parity/dom.py` mounts every Chrome parity scene with zgx-dom and compares it with the scene's own HTML in the same Chrome; every scene now matches it at 1x and 2x.
