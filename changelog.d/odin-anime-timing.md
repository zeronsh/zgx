---
section: added
---
- **Odin's animations time as Luau's** (`bindings/odin`): a `Tween` takes its own `composition` and `modifier`, and `Animate` takes `playback_ease` (a whole pass eased, anime's `playbackEase`) and `keyframes`: property sets in turn, each with its duration, delay and ease, or stops by percentage of the duration (`{at = 50, props = …}`, anime's `["50%"]`).
