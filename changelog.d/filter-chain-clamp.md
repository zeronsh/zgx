---
section: fixed
---
- **A brightness or contrast past 1 before another filter clamps between them** (zgx): `.brightness(1.4).contrast(0.7)` takes white to 217 as Chrome does, not 255 as one colour map made it. Such a view composites through the same filter chain as `.css_filter(..)`, step by step; plain boxes draw as before.
