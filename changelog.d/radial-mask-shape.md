---
section: fixed
---
- **A radial gradient mask off the centre is shaped as CSS draws it** (zgx): CSS's `ellipse farthest-corner` takes the farthest sides' shape, as a radial background already did; a mask's gradient took the box's, so one at (30%, 40%) differed from Chrome's by up to 13 levels across most of it.
