---
section: added
---
- **Odin and C: styles follow states** (`bindings/odin`, zgx-script's native trees): a style given a state in place of a value (`ui.w(width)` of a number state, `ui.bg(shade)` of an `Int` holding 0xRRGGBBAA, a text style of a text state, a switch of a boolean) restyles its element in place as the state changes, as Luau's `Reactive<T>` values do; `ui.reactive_style(f)` gives any style (a pair, sides, corners, a token) from a proc reading states. Such an element is styled apart, as one with a hover style is: a style given a value pays nothing new.
