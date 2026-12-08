---
section: added
---
- **Odin: deep links and issues** (`bindings/odin`): a router given a `scheme` (`Router_Options.scheme = "mail"`) takes the links the system opens the app with (`mail://thread/42`) to the route their path matches, and reports one that matches none once, as Luau's `ui.router { scheme }` does. That report is an issue: `report_issue` tells zgx's issue listeners (a window's host shows an error in its banner), and `on_issue` hears them, in Odin and C (`zgx_issue_report`, `zgx_issue_listen`).
