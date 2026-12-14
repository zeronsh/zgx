---
section: fixed
---
- **A component keeps its state as the first owner comes** (Odin and C bindings): a tree naming an element, built before the thread's first owner (a plugin loading), is built again in its place as the owner comes, its named elements then mount points. Its components were built again too, so their `use_state`, `use_new`, effects and computeds started over. Now each component is made again from what its build wrote the first time, so what the build made is the same, and is let go of once.
