---
section: added
---
- **An app decides which links in its text open, from scripts and Odin** (zgx-script, `bindings/odin`): `on_link_open = function(url) … end` on any node is asked before a link in its subtree's text opens (a click on an `href`, the Open Link menu item); `false` leaves it unopened, for an app that opens it in its own view or not at all. A guard further out is asked too, and both must let it. In Odin, `ui.on_link_open(proc(url: string) -> bool)`. Before, only a Rust view could provide `platform::LinkGuard`. `odin_parity` lists zgx's `platform` and `terminal` modules whole.
