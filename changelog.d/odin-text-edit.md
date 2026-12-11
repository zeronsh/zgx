---
section: added
---
- **Text fields move and delete as their keys do, from code** (zgx-script, `bindings/odin`):
  - `el:edit("word_left", true)` moves the caret or deletes as a key would, a move extending the selection with `true`: `"left"`, `"right"`, `"word_left"`, `"word_right"`, `"line_start"`, `"line_end"`, `"paragraph_up"`, `"paragraph_down"`, `"paragraph_start_up"`, `"paragraph_start_down"`, `"document_start"` and `"document_end"`, then `"backspace"`, `"delete_word_backward"`, `"delete_forward"`, `"delete_word_forward"`, `"delete_to_line_start"`, `"delete_to_line_end"` and `"transpose"`. In Odin, `ui.edit(r, .Word_Left, extend = true)`.
  - `el:set_history_limits(entries, bytes)` bounds a field's undo and redo; in Odin `ui.set_history_limits(r, entries, bytes)`.
  - Odin's `ui.append_text(doc, text)` adds to a long text state's end, sharing all but its last chunk, as `state:append` does in scripts.
  - `odin_parity` lists zgx's `text`, `text_layout`, `rich_text` and `text_edit` modules whole.
