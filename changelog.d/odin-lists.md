---
section: added
---
- **Odin: lists** (`ui.list`, zgx-c):
  - Rows are made only as they come into view, however many there are: `ui.list({count = items, height = 28, row = item_row})`. `count` is a number or an `Int` state.
  - `measured = true` gives rows their natural height, measured as they mount, with `height` as the estimate for the rest. `follow = true` keeps a measured list at its end as rows are added.
  - `key = item_key` keys rows by their items, so a row keeps its elements as its item moves. Its `ui.Row` carries its key and its place as a state that follows. The keys are asked for once per change of the count (or of a state they read), never per scroll step.
  - `ui.scroll()` is a list's scroll position, and `ui.wrap()` wraps text.
  - The C interface takes `LIST_MEASURED`, `LIST_KEYS`, `LIST_KEYED_ROW` and `LIST_FOLLOW` (ABI 3). These lists are zgx's own `measured_virtual_list`, `measured_rows` and `virtual_list`, as Luau's `ui.list` builds them.
