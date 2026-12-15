---
section: fixed
---
- **On Linux, a box whose corner radii reach past its middle antialiases its edge as Chrome does there** (zgx-gpu): over its slopes' sum, as before #3220, rather than one device pixel along its normal. Chrome on Linux spreads such a box's edge wider than an ordinary rounded box's (radii_overflow's edges 2.23 from Chrome's, now 0.27). On macOS, and for every other rounded box, the edge stays one device pixel, as Chrome draws it there.
