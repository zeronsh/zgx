---
section: added
---
- **Odin: interaction styles and variants** (zgx-c, `bindings/odin`):
  - `ui.hover`, `ui.active`, `ui.focus` and `ui.disabled` give an element its styles under the pointer, while pressed, focused or disabled.
  - `ui.variants(Tone, ...)` and `ui.variants2(Tone, Size, ...)` define a component's styles by variant, as Luau's `ui.variants` does: a base, options typed by the app's own enums (each with its interaction styles), and compound rules written as enum sets.
  - An element picks its options with `ui.variant(button_style, .Ghost, .Small)`, its own styles over the recipe's. A pick may be an `Int` state, and the element restyles in place as it changes.
  - Recipes are zgx-script's own: the same layering, the same rule for which property covers which.
