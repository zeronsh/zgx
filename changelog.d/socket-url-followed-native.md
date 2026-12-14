---
section: added
---
- **A socket opened from C or Odin follows a URL function**, as Luau's `ui.socket(function() … end)` does: `zgx_socket_options.url_of` writes the URL, and a state it reads changing (a room, a token) opens the socket again at once, its attempts from none. Odin's `ui.socket` takes a `proc(data: rawptr) -> string` too.
