---
section: added
---
- **Odin: reading states**: `ui.peek(s)` reads a state without following it, `ui.update(s, f)` sets it to what `f` makes of its value, and a text state's `ui.sub(s, from, to)` and `ui.find(s, query, match_case, limit)` read a part of it or search it where it is held (a long draft isn't copied out), followed as `ui.get` is.
