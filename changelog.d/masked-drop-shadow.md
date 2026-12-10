---
section: fixed
---
- **A masked view's drop shadow is masked where it lands** (zgx-gpu): as CSS masks what `filter: drop-shadow()` made, the shadow of a view with `mask` or `mask_gradient` now shows through the mask at the shadow's place, not at its caster's, and none of it past the mask. Before, it was the masked view's shadow: cut where the view was masked, not where it falls, and showing past the mask by its offset.
