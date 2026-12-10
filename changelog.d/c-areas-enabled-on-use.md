---
section: changed
---
- **C and Odin apps link only the areas they use**: the containers, events, controls, overlays and editing areas work once enabled (`zgx_area_containers` and the like, which the Odin bindings call as an area's first proc is used), so a statically linked app that uses none of them neither links their views nor has its loader relocate their tables at start.
