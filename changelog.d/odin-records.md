---
section: added
---
- **Odin apps keep lists of their own structs** (bindings/odin), as Luau keeps a list of tables: `ui.records(Mail)` makes a row for each record, and a write to one record (`m := ui.edit_record(rec); m.unread = false`) updates only the rows that read it. Records add, remove and move with their rows, `ui.sorted_records` keeps them in order, and `ui.record_list` follows them all. A record needs no state for each field, and none at all until something reads it.
