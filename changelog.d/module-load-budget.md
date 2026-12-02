---
section: fixed
---
- **A module's first run is a load, on a load's budget of its own** (zgx-script, `require`): a handler or timer requiring a large module the first time is no longer stopped by its call budget (50 ms), and a load's modules no longer share one load's budget (500 ms) between them. A module that runs away is still stopped, within its own budget; the caller's own time counts as before, and a plugin's modules stay on their caller's budget.
