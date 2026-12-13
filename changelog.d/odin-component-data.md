---
section: added
---
- **Odin components tell their instances apart** (Odin bindings): `ui.Tree`, `ui.Data_Grid`, `ui.Calendar` (and the date picker), `ui.Time_Field` and `ui.Command_Palette` take a `data` pointer, and `ui.show`, `ui.switch_view`, `ui.disclosure` and `ui.accordion` a `data` argument; their procs and builders run with `context.user_ptr` set to it. Before, they were plain procs with nothing of their own, so two file trees, a grid per document tab or an expandable row of a list sharing procs couldn't tell which was calling but through globals.
