---
section: performance
---
- **An idle window wakes once fewer** (zgx-desktop, macOS): kept rows let go of 30 s into idle ran a trim that owed Metal's queue a rest again, though the queue had gone back at 10 s with nothing drawn since: a wake at 40 s for nothing. An idle window now wakes for its trims (1.5 s, 2 s), its queue's rest (11.5 s) and its rows' release (30 s), then not again.
