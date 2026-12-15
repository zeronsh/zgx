---
section: fixed
---
- **Odin's bindings keep their per-thread buffers on the heap**: a highlighter's, decorations', line marks', atoms' buffers and the tables presence, `each` motion, resources and optimistic writes keep grew with the allocator of the call they first grew in, and a later call grew them through it after it was gone (an arena after its frame, a test's tracking allocator after its test), writing freed memory: Linux's Odin tests crashed now and then.
