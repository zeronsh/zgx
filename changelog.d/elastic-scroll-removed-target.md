---
section: fixed
---
- **A trackpad scroll whose handler removes what it went to no longer panics** (zgx): elastic scrolling walked up from the scroll's target after its handlers ran, and a row scrolled out of a list or a view rebuilt there left a removed node to walk from.
