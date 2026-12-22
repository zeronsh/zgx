---
section: changed
---
- **A row's children shrink from their max-content widths**, as CSS's flex basis: wrapping or truncated text in a narrow row gives way in proportion to its whole width, so two labels in a 50-wide row are 44.52 and 5.48 (Chrome's), where they were 38.23 and 11.77. A sized box beside long wrapping text now shrinks as in Chrome; `shrink_0` keeps it whole.
