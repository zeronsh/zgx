---
section: performance
---
- **A script reading a number, boolean or nil state gets it directly** (zgx-script): `state:get()` and `peek` of a scalar return it as Lua's own value, not through the conversions a table takes, about 100 instructions less per read. A style function reading a state as it re-runs (`bg = function() return if selected:get() == i then … end`) does this every run: the `script-update` gate cell takes 0.29% fewer instructions, `spans-follow` 0.21%.
