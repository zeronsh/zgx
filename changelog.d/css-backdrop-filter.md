---
section: added
---
- **CSS `backdrop-filter`** (zgx, zgx-script, Odin): `backdrop_filter = "grayscale(1)"` in Luau (a literal or a state), `backdrop_filter` in Odin and `Styled::css_backdrop_filter` in Rust (hidden for now) take CSS's `backdrop-filter`. `blur()` is the backdrop blur. Colour steps (`grayscale`, `invert`, `brightness`, `contrast`, `saturate`, `hue-rotate`, `sepia`) and `opacity()` show what lies behind the view through them, inside its rounded box and under its own paint, as Chrome's do. They composite through a layer shader reading the backdrop, with no new renderer path. The DOM writes the filter as given.
