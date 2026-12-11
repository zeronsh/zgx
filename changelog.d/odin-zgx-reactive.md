---
section: added
---
- **Odin: the time zone's offset, and zgx's state, timer and clock modules listed whole** (`bindings/odin`, zgx-c):
  - `ui.utc_offset()` gives the seconds local time is east of UTC, as `zgx::local_time::offset` does, and `ui.local_seconds()` the local time in seconds. In C: `zgx_utc_offset`.
  - `odin_parity` now lists zgx's `reactive`, `collections`, `task`, `timer`, `clock` and `local_time` modules whole: every item and method maps to its Odin proc or a reason.
