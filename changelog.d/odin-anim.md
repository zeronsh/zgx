---
section: added
---
- **Animated styles in Odin** (zgx-c, `bindings/odin`): `ui.animated(style, binding)` drives a style from a `ui.tween`, `ui.spring` or `ui.loop`, as Luau's do: a tween or spring follows a state (a bool, a number) to the style's value between `from` and `to` (numbers, colours or theme colours), a loop runs on its own, each frame stepped in Rust with no call into Odin. `ui.spring_to` runs a number state to a target on a spring, frame by frame in Rust, and tells `done` as it rests; `ui.spring_stop` stops it where it is and gives its speed. A headless interface, which has no frames, lands each at once.
