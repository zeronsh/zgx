---
section: performance
---
- **A style function's result is not copied on its way out** (zgx-script): a node styled by functions (`bg = function() … end`), with no shader layer or background image, returns the styles it made as it made them, where they were moved through two more steps, a copy of the whole style each. The `script-update` gate cell takes 0.71% fewer instructions.
