---
section: fixed
---
- **Screen readers say a drop-down's choice on Linux**: a `select` tells AT-SPI what is chosen (`valuetext`, as GTK 4's drop-down does), so Orca says "combo box, Apple" where it said only the label, and it opens by its action, as GTK's does. A drop-down on macOS and Windows gains the same press action.
