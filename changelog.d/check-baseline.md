---
section: added
---
- **`zgx check --baseline <file>` moves an existing app to strict mode a file at a time** (zgx-script): the file records how many errors each script may keep, and a check fails only where a script has more, printing just that script's errors. `--update-baseline` writes the counts and refuses to raise one, so they only go down. An app adopting checks late, with thousands of errors, can gate new errors in CI from day one instead of fixing everything first. `check::Baseline` does the same for hosts and tools.
