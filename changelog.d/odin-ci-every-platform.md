---
section: added
---
- **The Odin bindings are tested on macOS and Windows as well as Linux** (`bindings/odin`, CI): the Odin tests, the app test and the five examples run on each (`scripts/odin_ci.sh`, which runs them the same way on a developer's machine). Windows gets a job of its own (`windows-odin`: zgx-c is built on the static C runtime there and linked by Odin's linker), and macOS a step in the macOS job. On Windows the app test's terminal session runs through `cmd.exe`, and a page's events aren't checked (zgx-c's Windows build has no web view without `webview2`).
