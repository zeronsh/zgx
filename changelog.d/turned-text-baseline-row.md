---
section: fixed
---
- **Turned text stands on a whole pixel of its box's space, where Chrome puts it**: a line drawn through a turn, a skew or an uneven scale has its baseline laid out at the window's scale as Blink lays it out (its font's ascent and descent rounded there, the half-leading floored), its row then on a whole pixel of the transformed box's own space, as Chrome puts a turned line's row. It had kept upright text's rounding of the strut in points and no row: 14px/18px text at 1.25x sat 18 device pixels below its top, not Chrome's 17, and a line 7.5 pixels down its box half a pixel off any row. Chrome parity's transforms_text at 1.25x falls from 0.69 to 0.31 in mean difference with no other scene at 1x, 1.25x or 2x changed.
