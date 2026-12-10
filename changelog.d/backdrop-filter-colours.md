---
section: added
---
- **`backdrop_filter` lists** (zgx, zgx-script, Odin): CSS `backdrop-filter`'s colour functions, as `filter`'s list, on what lies behind a box inside its rounded corners and under its own content: `.backdrop_filter([Filter::Grayscale(1.)])` in Rust, `backdrop_filter = { {"grayscale", 1} }` in Luau and `ui.backdrop_filter({.Grayscale, 1})` in Odin. After `backdrop_blur` it filters what that blurred (CSS's `blur(…) saturate(…)` glass). Its own layer shader, apart from `filter`'s, so only a view asking for it reads its backdrop.
