---
section: fixed
---
- **Screen readers can tell how text looks**: a field's or a label's font, size, weight, italics, colour, underline and alignment go to the platform's accessibility API (AT-SPI's text attributes, macOS's and UIA's), as GTK's text does. Orca's read-formatting command says them where it said nothing. On Linux the size is in points, as ATK's is.
