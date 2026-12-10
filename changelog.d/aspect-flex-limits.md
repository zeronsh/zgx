---
section: fixed
---
- **A flex item's limits hold their own axes, none through its aspect ratio**, as in Chrome: `flex-grow: 1; aspect-ratio: 3; max-height: 50px` grown to 240 is 240×50, where its height's maximum held it to 150 wide. An automatic minimum (none named, no set size, not a scroll container) is still the other side's minimum through the ratio.
