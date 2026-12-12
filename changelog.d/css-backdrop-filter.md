---
section: added
---
- **CSS `backdrop-filter`** (zgx, zgx-script, Odin): `backdrop_filter = "grayscale(1)"` in Luau (a literal or a state), `backdrop_filter` in Odin and `Styled::css_backdrop_filter` in Rust (hidden for now) take CSS's `backdrop-filter`. `blur()` is the backdrop blur, and the colour functions (`grayscale`, `invert`, `brightness`, `contrast`, `saturate`, `hue-rotate`, `sepia`) are `backdrop_colors`: what lies behind the view through them, after the blur, inside its rounded box and under its own paint, as Chrome draws them. `opacity()` and `drop-shadow()` draw nothing behind. The DOM writes the filter as given.
