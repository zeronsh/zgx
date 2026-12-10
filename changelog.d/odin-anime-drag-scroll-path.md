---
section: added
---
- **Draggables, scroll-linked animations and motion paths in Odin** (zgx-c, `bindings/odin`): `ui.draggable(target, {...})` makes an element follow the pointer as anime.js's `createDraggable` does in Luau (axes, snapping, a container or bounds, friction, release velocity, the six callbacks), with `draggable_enable`, `_disable`, `_stop`, `_reset`, `_revert`, `_set_x`, `_set_y` and its `x`, `y`, `dragging`, `enabled` and `velocity`. `ui.on_scroll(container = …, enter = …)` as an animation's `scroll` plays or syncs it with a scroll view's position, with `enter`, `leave`, `sync` and its callbacks; `ui.motion_path(d)` moves an element along an SVG path (`x`, `y`, `rotate`, `length`).
- **An app's scroll view drives a scroll-linked animation** (zgx-script): an element found by its id inside an Odin or Rust app's scroll view now carries that view's offset, so `onScroll` sees it scroll, as it did only for Luau's.
