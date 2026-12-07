---
section: added
---
- **Plugins from C and Odin (zgx-c ABI 5)**: `zgx_owner_new`, `zgx_contribute`, `zgx_filter_text`, `zgx_filter_bool` and `zgx_retract` (with `ui.owner`, `ui.contribute`, `ui.filter` and `ui.retract` in the Odin bindings) add views before, after or in place of a native tree's named elements, filter their text and hide them, at once and wherever they are mounted, owners made after the tree included; `free` callbacks run once as an owner is taken back or the runtime ends. Elements with `ui.id`, `ui.class`, `ui.hook`, `ui.role` or `ui.label` are marked `ZGX_NODE_NAMED`; the Odin bindings check for ABI 5. They are zgx-c's `compose` feature (the Odin library's build turns it on): a C app linking zgx-c without it links none of the script engine owners may hold.
