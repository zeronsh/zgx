---
section: fixed
---
- **A C or Odin element with a tooltip keeps its children** (zgx-script): an area's props (a tooltip, a context menu, handlers) now apply after the node's children are added, so a tooltip holds the whole element; before, a button with `ui.tooltip` lost its label.
