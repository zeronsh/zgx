---
section: fixed
---
- **A line holding text of different sizes is as tall as CSS makes it** (zgx-text): each run stands on the shared baseline with its own half-leading, and the line reaches as far above and below as any run does, as Blink's line box does. A 22 px word in 14 px text on 28 px lines now makes a 30.84 px line of Geist, as Chrome's (31 at 1x), not 28. A selection's wash, which fills its line, now covers it as Chrome's does. Runs of one size in other families (markdown's inline code) keep the tallest line height.
