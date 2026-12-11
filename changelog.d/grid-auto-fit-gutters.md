---
section: fixed
---
- **`auto-fit` tracks that collapse at a grid's end take their gap with them**, as in CSS: two cells of `repeat(auto-fit, minmax(100, 1fr))` with a 10 gap in a 330-wide grid are 160 wide each, not 155 with a gap left at the end.
