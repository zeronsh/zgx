---
section: added
---
- **Odin: the rest of the events and overlays areas**: `ui.on_document_event`, `ui.on_click_with` (told the keys held), `ui.unfocused_keys()`, `ui.pointer_events(state)` followed, a virtual list's `ui.on_list_end(distance, …)`, `ui.on_list_start`, `ui.on_at_end` and `ui.list_keys()`, `ui.on_copy` (answering what a copy puts on the clipboard), and `ui.shortcut_owner(keys)` (C: `zgx_shortcut_owner`, `zgx_copy_answer`). A modal's, popover's or menu's `ui.build(content)` makes its content each time it opens; a submenu takes `ui.trigger_id` and `ui.on_close`; `ui.context_menu_span` is told the run and link it was asked on; `ui.hoist(holder, content, …)` draws content in the window's top layer over its holder.
