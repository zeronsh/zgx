---
section: added
---
- **Odin: WebSockets**: `ui.socket(url, opts)` keeps a `ws://` or `wss://` connection open, as Luau's `ui.socket`: `status`, `attempt`, `retry_in` and `buffered` are states, `send` (text or binary) waits while it isn't open, and a connection that ends or fails opens again after a growing wait (`reconnect`) until `close_socket`. C has `zgx_socket_open` and its functions, over zgx-run's transport (zgx-c's `socket` feature, on by default); zgx-script's socket core no longer needs a script, so both share it. Headless tests reach an echoing peer (`ui.echo_sockets`).
