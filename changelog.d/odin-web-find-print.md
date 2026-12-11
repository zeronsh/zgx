---
section: added
---
- **Web views find, print, step their history, decide navigations and serve app schemes, from scripts and Odin** (zgx-script, `bindings/odin`):
  - `web:find(text, { backwards, case_sensitive })` finds as a browser's find bar does: a promise of `{ found, matches }`. `web:clear_find()` ends it. `web:print()` shows the platform's print dialog.
  - `web.back_list` and `web.forward_list` list the pages back and forward (`{ url, title }`, nearest first), and `web:go_to_history(n)` goes `n` pages.
  - `web:set_navigation_policy(function(nav) … end)` decides each navigation before it starts: `false` cancels it.
  - `ui.web` takes `scripts` (run in each page before its own) and `schemes` (`myapp = function(request) return { status, headers, body } end` serves `myapp://…`). Before, only Rust could set these.
  - In Odin: `ui.web_find`, `ui.web_clear_find`, `ui.web_print`, `ui.web_history`, `ui.web_go_to_history`, `ui.web_navigation_policy`, `Web_Options.scripts` and `Web_Options.schemes` (served with `ui.scheme_respond` or `ui.scheme_fail`).
  - `odin_parity` lists zgx's `web_view` and `native_view` modules whole.
