---
section: fixed
---
- **An app exits safely with a web view open on Linux** (zgx-desktop, `webkitgtk`): exiting the process (`std::process::exit`, or `main` returning) while a page was live could crash with SIGSEGV, as WebKit's and GLib's teardown ran while GTK's thread was still inside WebKit. GTK's loop now stops first, waiting at most 2 s.
