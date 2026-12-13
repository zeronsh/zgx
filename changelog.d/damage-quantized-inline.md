---
section: performance
---
- **Damage rounds to whole points without calling libm** (zgx, x86-64): every damage rectangle's four edges were rounded by calls into libm's `floorf` and `ceilf`, which x86-64's baseline can't inline. They are now rounded together in one SSE2 vector, with the same values. The gate's `marks-rust` cell costs 5.8% fewer instructions, `anime` 5.2%, `terminal` 2.9%, `animate` 2.1%, `script-layout` 2.0% and `style` 1.7%.
