---
section: fixed
---
- **A blurred layer's drop shadow lies under its box** (zgx-gpu): a node with both `blur` and `drop_shadow` drew its shadow moved from its blurred content's bounds, which reach three deviations past the box, so the shadow came out that much larger and further up and left (a dark halo on every side). It is now moved from the box, as Chrome's is: `blur(2px) drop-shadow(3px 3px 4px …)` 10.34 → 0.14 mean error.
