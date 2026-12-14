---
section: performance
---
- **Odin and C trees make each element's children where they go** (zgx-c's tree builder): a child is made in place in its element's children, not returned and then moved in. On a scroll step, a list's rows in Odin cost +1.5% over the same list in Rust (was +2.2%) and a measured list's +3.0% (was +3.5%).
