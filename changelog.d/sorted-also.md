---
section: added
---
- **`ui.sorted`'s `contains` test can search several fields** (zgx-script): `also = { "from" }` names other fields that may hold the text instead, so a search of a subject and its sender is read in Rust, with no script call per item (new, pending Wing's OK). The mail example's search uses it.
