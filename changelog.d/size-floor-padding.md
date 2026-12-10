---
section: fixed
---
- **A box is never smaller than its padding and border**, as CSS's `box-sizing: border-box` has it: `w = 2` with 12 of padding each side is 24 wide (Chrome's), not 2, and a 12 × 7 box with 4 of padding and border each side is 12 × 8. `w = 0, grow = 1` with padding now grows from its padding, as `width: 0; flex-grow: 1` does in a browser.
