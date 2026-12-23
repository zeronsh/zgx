---
section: changed
---
- Eases take CSS's timing functions as CSS has them, matching Chrome's to 2e-5: `ease`, `ease-in`, `ease-out` and `ease-in-out` are CSS's cubic Béziers (they were anime's power curves, or not an ease), `step-start`, `step-end` and `steps(n, jump-start | jump-end | jump-none | jump-both)` step as CSS steps (`jump-start` was a ceiling, none at 0), and `linear()` takes a value held between two positions. A `ui.tween` sent back mid-flight to where it began takes only the share of its duration it had come, as a reversed CSS transition does.
