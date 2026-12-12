---
section: fixed
---
- **A sharp box shadow's edge is antialiased over a device pixel**, as the box's own edge and Chrome's are: a shadow with no blur (a focus ring's spread, a hard drop shadow) stepped from none to all on whichever side of a pixel's centre its edge fell, so a fractional offset or spread showed a jagged or shifted edge. Boxes with one draw with the corners module, whose shader antialiases it; others' shaders are unchanged.
