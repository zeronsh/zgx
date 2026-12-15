---
section: performance
---
- **Odin and C elements with handlers, roles or tooltips build with fewer copies** (zgx-script): the properties of events, controls, overlays, containers and the rest are applied to an element's view where it is, rather than the view (hundreds of bytes) being moved into and out of each function on the way. A mail row in Odin builds and mounts in 3.7 thousand fewer instructions (98.6 thousand, against 84.5 thousand for the same row in Rust).
