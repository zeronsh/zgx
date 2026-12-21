---
section: fixed
---
- **Scripts written before every script was equal load again** (zgx-script): an element's `private = …` or `hook = false` is ignored as the script runs instead of failing it, and the `removed-api` lint still says to leave it out. A script beside the root's command ids are its own again: its `ui.command { id = "open" }` is `<script>/open` (an id it already wrote as `<script>/open` stays), so two scripts that each declare `open` both load. Before, an app's copied files that still set `hook = false`, and any two scripts sharing a command id, stopped loading.
