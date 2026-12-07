---
section: changed
---
- **Corner radii fit a box as CSS fits them** (zgx-gpu): where a side's two radii overflow it, all four are scaled by one factor, the least of a side's length over its two radii, and a corner may then reach past the box's middle, as in browsers. A box 100 by 60 rounded 60 on top is a dome, rounded 50, where zgx held each corner to half the box (30). Boxes whose corners reach past the middle draw with the corners pipeline that continuous corners use; every other box draws as before, at no cost. Rounded clips fit alike and hold each corner to half the box, so a clip's corner can be rounder than before (4.8 where it was 6 above). Direct3D 11 draws such corners held to half, as it draws continuous ones circular.
