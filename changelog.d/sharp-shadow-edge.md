---
section: fixed
---
- **A sharp box shadow's edge is antialiased over a device pixel**, as the box's own edge and Chrome's are: a shadow with no blur (a focus ring's spread, a hard drop shadow) stepped from none to all on whichever side of a pixel's centre its edge fell, so a fractional offset or spread showed a jagged or shifted edge. The shadow's quads draw with the corners module, which ramps that edge; its box's fill, and every box without one, draw with the shaders they did.
