---
section: added
---
- **`ui.background(path, arg)` runs Luau work off the interface's thread**, as Odin's `ui.background` does: the module at `path` returns a function, run in a VM of its own with a copy of `arg`, and a promise settles with a copy of what it returns (plain data both ways). On the desktop it runs on a thread of its own; in a page, which has one thread, at the next turn, so it mustn't block.
