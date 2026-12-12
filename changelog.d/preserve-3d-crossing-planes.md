---
section: fixed
---
- **Planes crossing in 3D cut each other** (zgx, zgx-gpu): children kept in 3D (`preserve_3d`) paint in the order Chrome's BSP tree gives, and a layer crossing another's plane paints in two parts, its far part under that plane and its near part over it, where the cut runs level or upright in the layer's box (a card turned about one axis). A card standing out of its tipped floor now hides below it, as in Chrome; a slantwise cut keeps the former order by centres.
