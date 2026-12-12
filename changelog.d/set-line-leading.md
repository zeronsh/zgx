---
section: fixed
---
- **A line set as tall as its font's ascent and descent at 1x has Chrome's leading at a device scale** (zgx-text, zgx-gpu): 22 px Geist on a 28 px line was drawn with no leading at 2x, as a normal line measured at 1x is, so its baseline sat a device pixel below Chrome's (44 and 13 device pixels in a line of 56). Only text whose lines are normal and measured at 1x keeps that; canvas text does.
