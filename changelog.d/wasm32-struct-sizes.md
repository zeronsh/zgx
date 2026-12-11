---
section: fixed
---
- **A page's structs are checked for size too.** zgx asserts the wasm32 sizes of the structs Odin shares with it (layers, recipes, nodes, props, trees, window options, menu entries, displays, window info) and Odin asserts the same numbers of its copies, so a field added on one side fails both builds in a page as it already did on the desktop.
