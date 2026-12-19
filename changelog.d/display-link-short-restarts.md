---
section: fixed
---
- **macOS timer-driven virtual lists keep their update rate while preparing rows ahead.** Short display-link stops no longer count as refresh intervals: the measured period and phase survive a pause, but consecutive samples start afresh. Callbacks from a stopped or previous run cannot alter the refresh grid or deliver a stale frame.
