---
section: changed
---
- **Clamped and truncated text is sized as CSS sizes it** (zgx, zgx-text): an ellipsis is drawn, not measured. A truncated label too narrow for its line needs its whole line (its min-content), as Chrome's `white-space: nowrap; text-overflow: ellipsis` does; a clamp's min-content is its longest word, one past the clamp too, and its clamp's lines tall. Rows and grids laid out by taffy let a truncated label give way as zgx's own rows do (CSS's `overflow: hidden`). A box around a truncated label now needs the label's whole line unless it sets a minimum (`min_w`), as in CSS. Measuring a clamp no longer shapes its ellipsis: the library scroll bench retires 5% fewer instructions.
