---
section: fixed
---
- **Text with a line height in pixels stands where Chrome puts it at every scale** (zgx-text, zgx-gpu): a line as tall as its font's rounded ascent and descent (14 px of Geist in 18) was drawn on its ascent as a normal line is, a device pixel lower than Chrome at 1.25x and 2x, where the line's leading is negative and its half floors. The `text_tight_lines_geist` parity scene goes from 6.01 to 0.02 at 1.25x.
