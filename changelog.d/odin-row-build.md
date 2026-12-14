---
section: performance
---
- **Odin and C trees build their elements with less copying** (zgx-c's tree builder): an element's children go into it as one vector, not moved through it one by one, and its styles apply in one pass over its properties. A measured list's scroll step in Odin is 2% cheaper, +3.4% over the same list in Rust (was +5.6%); fixed rows +2.4%, states −0.7%.
