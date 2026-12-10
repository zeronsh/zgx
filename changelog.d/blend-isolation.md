---
section: fixed
---
- **Blends mix within the groups CSS makes** (zgx, the DOM): a blended child alone in a translucent or colour-filtered view mixed with what lay under the view, as if nothing grouped it; such a view now groups, as CSS isolates opacity and filters, and its blend (or backdrop blur) mixes within it. Views that get a blend or a backdrop blur later group then too. The DOM writes `isolation:isolate` for `isolated(true)`. A `blend` category of Chrome scenes checks all sixteen modes, isolation and the stacking contexts CSS groups: each matches Chrome to the level.
