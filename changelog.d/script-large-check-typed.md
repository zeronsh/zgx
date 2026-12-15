---
section: performance
---
- **Telling a small value from a large one no longer walks into its numbers and strings** (zgx-script): each state a script reads as a table is first counted to see whether its table is cached (`CACHED_FROM`, 16 items). The count went through a dynamic iterator and a call for every field, about 40 instructions each, and now counts a row's plain fields in a loop. The `list-state` gate cell takes 1.48% fewer instructions, `app-mail` 0.51%, `app-dashboard` 0.50%, `script-update` 0.15%.
