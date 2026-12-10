---
section: added
---
- **Odin: the component library** (`bindings/odin`): `ui.tree` (items from a `children` proc, loaded as they open), `ui.data_grid` (rows by a `cell` proc, sorting, the current cell, selection, edits, columns resized and moved), `ui.calendar`, `ui.date_picker` and `ui.time_field` (dates as "2026-10-23", times as "09:30", with `on_change`), and `ui.command_palette`, each with its value in states both ways; `ui.days_in_month`, `ui.is_leap_year` and `ui.fuzzy_score`. A list a state holds (a tree's open ids, a grid's selected rows) is one item a line: `ui.lines_of`, `ui.rows_of` and their setters.
