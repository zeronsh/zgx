---
section: added
---
- **Find in page and the window's text selection, from code** (zgx-script, `bindings/odin`):
  - `ui.find_in_page` drives the window's find bar for an app's own Find menu or toolbar: `open()`, `close()`, `find(query)`, `use_selection()` (⌘E), `next()`, `previous()`, `set_enabled(on)` (off: ⌘F is the app's) and `status()`, `{ open, query, count, done, current }`. In Odin, `ui.find_open`, `ui.find_close`, `ui.find_query`, `ui.find_use_selection`, `ui.find_next`, `ui.find_previous`, `ui.find_enabled` and `ui.find_status`.
  - `ui.text_selection` reads the window's selected text (`text()`, `html()`, `has()`), clears it, selects all the selectable text holding an element (`select_all(el)`) and shows the platform's definition of the selected word (`look_up()`). In Odin, `ui.selected_text`, `ui.selected_html`, `ui.clear_text_selection`, `ui.select_all_text(r)` and `ui.look_up_selection`.
  - An input's `el:copy()` and `el:cut()` are its selected text as its Copy and Cut give it (nothing from a password field), and `el:range_boxes(first, last)` is the box of each line its text runs on, as a popover under a mention's chip wants. In Odin, `ui.copy_text(r)`, `ui.cut_text(r)` and `ui.range_boxes(r, first, last)`.
  - `odin_parity` lists zgx's `widgets` module whole: `Ui` and `EditorHandle`, each method its Odin proc or why a host's alone calls it. Items a module re-exports with `pub use` that are hidden everywhere they are declared are no longer counted as API.
