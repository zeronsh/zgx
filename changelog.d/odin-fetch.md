---
section: added
---
- **Odin: HTTP requests**: `ui.fetch(url, done, {method, headers, body, on_chunk, on_event, on_progress})` over HTTP and HTTPS, each request on a thread of its own and answered on the interface's thread; `on_chunk` and `on_event` hear a body as it arrives (text in whole characters, server-sent events), and `ui.cancel_fetch` closes its connection at once. zgx-c builds zgx-run's transport as its own (feature `fetch`, on by default).
