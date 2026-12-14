---
section: added
---
- **Odin's lengths take Luau's texts**: every length proc has a string overload (`ui.p("10%")`, `ui.gap("12px")`, `ui.basis("auto")`, `ui.top("50%")`), and a text reaching a length through the C interface lowers as a script's does: `"auto"`, a percentage, pixels, or size math where the style takes it (`ui.w("min-content")`, `ui.max_h("calc(100% - 48px)")`). Before, only `"auto"` did, and the other texts stayed strings no length read.
