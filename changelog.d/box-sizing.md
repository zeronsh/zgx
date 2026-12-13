---
section: added
---
- **A box's width and height can measure its content alone**, as CSS's `box-sizing: content-box`: `box_sizing(BoxSizing::ContentBox)` in Rust, `box_sizing = "content-box"` in Luau and Odin. Its padding and border are added to the sizes in points it is given (`w`, `h` and their limits). Before, every size measured the whole box (`border-box`).
