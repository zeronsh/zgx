---
section: fixed
---
- **`w = "fit-content"` fits an absolute box in the room its insets and margins leave**, as CSS's shrink-to-fit width: `left: 220px` in a 300-wide containing block holds a box of long text to 80, where it took its whole one line (145 in Chrome parity's `geo2_intrinsic`). `min-content` still bounds it below.
