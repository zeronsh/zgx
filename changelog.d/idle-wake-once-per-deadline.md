---
section: performance
---
- **A deadline wakes the loop once** (zgx-desktop, macOS): winit's waker, a timer repeating every 0.1µs, was armed again as it fired, so every timed wake (a caret's blink, an animation's next step, an idle window's trims) ran the loop a second time for nothing. Its timer now fires only when set; polling sets it each turn.
