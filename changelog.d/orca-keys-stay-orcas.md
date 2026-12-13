---
section: fixed
---
- **Orca's commands no longer type into a zgx window on X11**: a window focused before a screen reader first reads it says it is active (`window:activate`), as GTK's does. libatspi moves Orca's key grabs onto the focused window only when told so; before, Orca's keypad commands (Enter's "where am I", 8's current line) also reached the app as typing.
