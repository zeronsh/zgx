---
section: fixed
---
- **A `display: contents` node takes no pointer it has no handlers for** (zgx): it lays out no box, but hit-testing gave it the box of what it holds, so a layer the pointer passes through still took every press, wheel and drag over its box once it sat in one. That includes what holds a component in place while scripts add beside it, so loading such a script turned a full-size pass-through layer into a wall over everything under it. Contents nodes of every kind now have no box to hit, unless they listen themselves.
