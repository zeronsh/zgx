---
section: performance
---
- **An editor's find marks and its find bar share one search**: a text area's `find` marks are answered from the searches a text state keeps (`state:find`, `state:count`; Odin's `ui.find` and `ui.count_matches`), so a query counted and marked reads the text once, and a letter typed and taken back reads it not at all, until the text changes.
