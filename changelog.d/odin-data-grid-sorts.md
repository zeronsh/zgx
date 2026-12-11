---
section: added
---
- **Odin's data grid sorts its rows itself, keeps a selection by key, and follows its columns** (Odin bindings, C interface): `ui.Data_Grid` takes `sorts` (the grid orders its rows as its headers say, by the cells' text, numbers by value, or by `compare`; every row it gives and takes, the current one and the selection too, is then the app's, as Luau's grid's records are), `key` (the selection holds the selected rows' keys, so it stays on its rows as they move, come and go, sorted by the app or the grid), and `columns_of` (columns read as a computed value, changing as the states it reads do). Before, an Odin app sorted its rows itself, its selection named places that the next sort moved, and its columns were fixed as the grid was built.
