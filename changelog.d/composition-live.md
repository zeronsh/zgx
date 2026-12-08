---
section: changed
---
- **What scripts add while the app shows applies at once**: `ui.contribute { target, … }` and `ui.filter { … }` called after a script has loaded (in a handler, a command, a task) apply where their target is mounted, list rows and shown branches included; before, they waited for the next load. They go with the script, as what it added as it loaded does (`set_scripts` without it, a reload). What native code adds and takes back reaches list rows, shown branches and every host on the runtime at once too.
