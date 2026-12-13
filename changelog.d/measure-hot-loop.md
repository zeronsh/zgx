---
section: performance
---
- **Layout measures run fewer instructions, and changes to their rare paths no longer move them** (zgx): flex distribution, absolute children and unusual text measures sit behind narrow calls out of the measure's hot loop, and a line no child grows or shrinks in skips flex's setup. Counted under cachegrind, script-update runs 0.65% fewer instructions, mount-wrap 0.84%, pointer-move 0.64%, layout-drag 0.39% and mount 0.32%.
