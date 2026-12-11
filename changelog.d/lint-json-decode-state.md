---
section: added
---
- **Lint `json-decode-state`** (zgx-script): `ui.json.decode`'s tables handed whole to a state (`ui.state`, `ui.shared`, `ui.persist`, `ui.use_state`, `:set`, `ui.set`) and changed by nothing, directly or through a local that is only indexed, measured or looped over. Decode makes a table of every list and object and the state converts each again; `ui.json.data(text)` (or `ui.json.load(path)`) hands the state the JSON's value without them. A local written, called on, given to `pairs`, `table.*` or any other function keeps `decode`.
