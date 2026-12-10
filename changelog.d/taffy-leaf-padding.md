---
section: fixed
---
- **In a line that sets a flex basis (or wraps, or any other layout option), a child never starts smaller than its padding and border, and gives up room by its content when shrinking**, as CSS does: `basis = 0, grow = 1` with 50 of left padding beside a bare one, in 300, is 175 to 125 (Chrome's), not 150 to 150.
