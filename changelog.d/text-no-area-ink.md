---
section: performance
---
- **A text box of no area is not measured for its ink** (zgx): damage measured a text's ink at its box's width, and a new row's texts, measured but not yet placed, were each broken at a width of 0 as the row's old place was damaged. A renderer cuts a text to its box (outside a layer, and where no shadow reaches past it), so a box of no width or height paints nothing and has no ink to measure. Mounting new text rows takes 6% fewer instructions, streaming markdown 3.6% fewer.
