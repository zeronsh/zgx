---
section: performance
---
- **A style function returning a hex colour is read without a UTF-8 check** (zgx-script): `"#ff8800"` from `bg = function() … end` is copied as it lies on the Lua stack and checked once, as it is parsed into a colour, not on every run. The `script-update` gate cell takes 0.56% fewer instructions, `spans-follow` 0.42%.
