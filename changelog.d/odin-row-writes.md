---
section: performance
---
- **Odin and C rows build with fewer moves and allocations** (zgx-script, `bindings/odin`): Odin writes an element's properties and children in place, in room made once, rather than appending each; a `show` or `switch` given only its own properties is not passed through the areas again, which would read none of them; an element's followed styles and interaction styles are kept inline rather than allocated. A mail row in Odin builds 2.6 thousand instructions cheaper: a row scrolled costs 362 thousand, +4.0% over the same app in Rust (was +5.4%).
