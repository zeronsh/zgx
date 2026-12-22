---
section: added
---
- **Odin recipes take three and four axes** (Odin bindings): `ui.variants3` and `ui.variants4`, with `ui.when3` and `ui.when4` for their compound rules (an empty set: any option of that axis), as Luau's `ui.variants` has. `ui.variant` takes each axis's option fixed or as an `Int` state, mixed freely (`ui.variant(style, .Ghost, size, .Round)`). Before, an Odin recipe stopped at two axes.
