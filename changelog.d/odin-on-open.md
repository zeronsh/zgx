---
section: added
---
- **Odin: what the app is asked to open**: `ui.on_open(f)` hears the files and URLs the system hands the app (a file opened with it, a link to its scheme, a second launch's), several handlers each hearing them (a router's beside the app's own), and what came before the first waiting for it. `ui.open_urls(..)` hands them the files the app's command line names, as the system does.
