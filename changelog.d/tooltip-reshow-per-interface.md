---
section: fixed
---
- **A tooltip waits its rest after another interface's tooltips** (zgx): one left showing as its interface closed (a headless test ending with one open) or removed while it showed was counted as showing for good, and one closed on another virtual clock (another headless interface's) counted as just closed, so every later tooltip on the thread showed as a reshow, at once or after the platform's short wait, whatever its own `delay`.
