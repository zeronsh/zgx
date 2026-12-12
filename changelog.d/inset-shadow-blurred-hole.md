---
section: fixed
---
- **A blurred inset shadow is its hole blurred, as Chrome draws it** (zgx-gpu): near a box's corner it has both sides' shadow, and round a rounded box the hole's curve is blurred. It was worked out from the distance to the hole's nearest edge, so it came out lighter in the corners: by up to 14 levels of 255 in a square box. Against Chrome, the inset scenes' difference is about half what it was at every scale.
