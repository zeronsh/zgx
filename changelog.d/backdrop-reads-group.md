---
section: fixed
---
- **A backdrop blur reads the group CSS makes** (zgx): under a translucent or colour-filtered view, a backdrop blur or a layer shader reading `zgx_backdrop` read the window, as if nothing grouped it. Such a view now groups, as CSS's backdrop root, whether the blur came first or later, as blends already did.
