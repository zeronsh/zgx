---
section: added
---
- **C and Odin focus and scroll into view take Luau's options**: `zgx_ref_focus(ref, scroll)` (Odin's `focus(r, scroll = false)`) leaves the scroll views where they are, as `el:focus({ scroll = false })`, and `zgx_ref_scroll_into_view`'s `animate` (Odin's `animate = false` or `true`) jumps or eases whatever the system's motion setting. The headless interface's `wait` now steps timed interactions (a scroll easing into view, a spring back, a key sequence) as a window's host does.
