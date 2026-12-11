---
section: performance
---
- **Mounting copies each node's styles twice fewer** (zgx): a style effect took its 320-byte `Styles` in, then moved them to a mutable binding, and every appended node's 176-byte `Style` was taken back through a `match` laid out left to right; both now stay where they are. Mounting 2,000 rows (mount) is 0.44% fewer instructions, new text (mount-text) 0.46%.
