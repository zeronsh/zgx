---
section: added
---
- **Odin's web and terminal handlers take data**, as Luau's closures hold what they need: `on_web_event`, `on_term_event`, `on_web_download`, `on_term_clipboard_read`, `web_navigation_policy`, `save_download` and the replies of `web_eval`, `web_find`, `web_clear_site_data` and `web_snapshot` take a `data` pointer handed back with each call, so one handler serves many pages and knows which spoke. `zgx_web_tell` and `zgx_term_tell` (Odin's `web_tell`, `term_tell`) tell a handler an event as an engine would, for tests.
