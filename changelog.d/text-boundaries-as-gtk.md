---
section: fixed
---
- **Screen readers on Linux get words, sentences and lines around an offset as from GTK**: zgx answers AT-SPI's older text calls (`GetTextAtOffset`, `GetTextBeforeOffset`, `GetTextAfterOffset`), which Orca still makes, and sentences, as GTK 3 does. Before, it had none of the older calls and refused sentences.
