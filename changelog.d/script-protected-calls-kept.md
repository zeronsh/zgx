---
section: performance
---
- **Converting state for a script makes no C functions** (zgx-script): each table of state a script reads was made in a protected call that allocated two Luau closures, later collected. They are now made once per VM. A row's record read through `ui.call_sync` and a list of rows each cost about 700 instructions less: `app-dashboard` takes 0.68% fewer instructions, `script-update` 0.5%, `micro-vscroll-variable-luau` 0.45%.
