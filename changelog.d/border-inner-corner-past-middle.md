---
section: fixed
---
- **A border keeps its width round corners that reach past a box's middle** (zgx-gpu): a tab's dome with a border drew it thinner along the curve (a 3 px border under 2 px) because its inner corner was held to half the inside box. The inner radius is now the outer less the border, as CSS's padding edge, as in Chrome.
