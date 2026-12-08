---
section: added
---
- **Odin: a router** (`bindings/odin`): Luau's `ui.router` in Odin, routes named by an enum's values so a misspelled one doesn't compile. Each route is a path with `:params`. The route now and its path are states, so `route_is` and `route_param` are tracked. `navigate`, `replace_route` and `open_route` move it; `go_back` and `go_forward` walk the history, which keeps the last 100 places unless `history` says otherwise. `router_view` makes the route's view again at every move, and goes back and forward on the mouse's back and forward buttons and the commands `router.back` and `router.forward` (⌘[ and ⌘] on macOS, Alt+← and Alt+→ elsewhere). Headless tests click with any mouse button (`click_button`, C's `zgx_headless_click_button`).
