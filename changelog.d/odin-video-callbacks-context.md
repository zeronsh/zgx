---
section: fixed
---
- **Odin: video calls call back in their caller's context** (`bindings/odin`): a video call (`render_view`, `render_still`, `video_compositions`, a stage's or a film's steps, an encode, a player's lookups) ran the Odin it called back (builds, errors, progress) in the last `run`'s or `headless`'s context on its thread, which was an earlier test's with its allocators gone (compositions listed empty, or a trap) or nothing at all before `run`. It now runs them in its own caller's, and restores the one before.
