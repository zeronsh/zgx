---
section: performance
---
- **Odin's list rows build with less of a C tree's area work** (zgx-script, `bindings/odin`): an element's own styles apply as they are read when no recipe merges them; a `selected` test is called as it is, not boxed twice; drag's properties are looked at only where one is given; an element with only focus and blur handlers is told them by a listener of its own. `ui.id(prefix, n)` writes a row's id with no formatting. In the mail example a row scrolled costs 367 thousand instructions, +5.4% over the same app in Rust (was +8.1%), and a search keystroke is 4% under Rust; the C cells are unchanged.
