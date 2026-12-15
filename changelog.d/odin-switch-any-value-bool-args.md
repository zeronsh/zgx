---
section: added
---
- **Odin's `switch_view` chooses by a text or boolean state, and messages take booleans**, as Luau's `ui.switch` takes any value and `ui.t` reads a boolean as "true" or "false" for a select. The native switch takes `STATE_STR` (its case given a lent `RawStr`) and `STATE_BOOL` (0 or 1), and `zgx_t` a `STATE_BOOL` argument.
