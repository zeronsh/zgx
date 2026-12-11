---
section: added
---
- Odin: `persist(key, initial)`, a state saved across runs as Luau's `ui.persist` is: each key one JSON file in the app's storage (its application id's data directory, or `persist_storage(dir = …)`), saved within 250 ms of a change off the interface's thread and as the app ends. C: `zgx_persist_storage`, `zgx_persist_int`, `_num`, `_bool`, `_str`, `zgx_persist_save`.
