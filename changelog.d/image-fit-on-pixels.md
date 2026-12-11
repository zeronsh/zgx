---
section: fixed
---
- **A fitted image lies on the pixels Blink snaps it to** (zgx): an image's `object_fit` and `object_position` place its picture by its insets, not by a translation. The walk adds a translation after it snaps the box, so a picture 15 points into a box 10 points in was painted at 1.25x from 32 (13 + 18.75), not 31 (12.5 + 18.75). A fractional offset was also drawn between pixels at any scale (a `contain` letterbox at 1x). Against Chrome, image_fit goes from 4.37 to 0.01 at 1.25x and from 0.75 to 0.00 at 1x.
