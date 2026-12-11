---
section: added
---
- **Odin: lists with motion, as Luau's `ui.each` options** (`bindings/odin`, zgx-c). A keyed `ui.each` (`key` or `items`) takes:
  - `animate`: rows that stay slide to where a change puts them (`move_ms`, `move_ease`; a spring by default).
  - `enter` and `exit` (anime's properties, timed by `opts`): new rows play `enter`; a row whose item went leaves the flow where it stood, so the rows after it close up, and plays `exit` before it unmounts. It takes no input meanwhile. `initial` has the first rows enter too.
  - `reorder(from, to, data)`: the person drags rows into a new order (a line shows where a row would drop) or moves the focused row with Alt+Up and Alt+Down. A keyboard move is heard as "Moved Inbox to position 2 of 5", the row named by `item_label`.
  - `ui.on_drag_leave` takes a pointer of the app's, as `on_drag_over` and `on_drop` do.
