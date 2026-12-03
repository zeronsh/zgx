---
section: added
---
- **A script's modules can be named as the app's** (zgx-script): `Script::app_root` (`Script::file(name, path).app_root(dir)`) names the modules the app's VM runs from that folder of the script (a `ui.override` replacement and what it requires) by their path in it, as the app's own are, and their states with them (`ds/map.luau::open`), where they were named by their full path on the disk. A module an app moves into a script it ships keeps its saved state, and errors name no folder of the machine's. `Script` has the new field: `app_root: None` (what `Script::file` and `Script::code` give) keeps the full paths.
