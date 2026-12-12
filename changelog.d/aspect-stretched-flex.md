---
section: fixed
---
- **A stretched flex item of an aspect ratio sizes from its row's height**, as in Chrome: `aspect-ratio: 2` in a 26-high row is 52 wide, where it was 0. A set width under a limit on the other axis keeps its width (`width: 30px; aspect-ratio: 1; max-height: 20px` is 30×20).
