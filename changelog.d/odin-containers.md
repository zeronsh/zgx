---
section: added
---
- **Odin: containers and dynamic children**: `ui.overlay`, `ui.grid({…})`, `ui.scroll({…})` and `ui.scroll_x` (`ui.offset`, `ui.follow`, `ui.overscroll_contain`, `ui.wheel_across`, `ui.paging`, `ui.scrollbar`, `ui.scroll_padding`), `ui.split` (`ui.size`, `ui.vertical`, `ui.second`, `ui.split_min`, `ui.split_max`, `ui.min_rest`), `ui.show(state, then, otherwise)`, `ui.switch_view(state, case_of)` (Luau's `ui.switch`) and `ui.each({count, row, key})`, every row made (keyed rows keep their elements as items move). Branches are made as they show. zgx-c native trees take a bool state as a property's value (Odin's `TAG_STATE_BOOL`).
