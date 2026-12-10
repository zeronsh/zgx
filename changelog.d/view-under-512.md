---
section: performance
---
- **A view is 512 bytes, from 600** (zgx): its hover, active, focus and disabled styles stay inline, with nothing allocated for them; a widget's own looks are added as it mounts, on the stack; changing interaction styles (`reactive_interaction`), `disabled`, `events` and `focusable` are in its boxed rare fields; and its `on_mount` callbacks are one chained box, not a list (a view with one allocates once, not twice). Counted over every view the gate's scenes mount, the boxed ones are set on few views. A view moves whole through every builder call and level of mounting, and at 512 bytes each move copies 128 bytes fewer.
