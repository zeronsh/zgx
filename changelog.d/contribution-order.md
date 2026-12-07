---
section: changed
---
- **Scripts beside the root apply in one order, whichever loads first**: what several scripts add at one element (before or after it, a filter, a slot's contributions) goes by script name, then in the order each script added it, never by load order. Of several scripts replacing one element, the last in that order shows; a debug build tells the others, in `host.contributions()` and as their script's error. Check an app whose scripts replace the same element: the one that shows may change. What scripts add is now kept by the host under each script, replaced as that script loads again and taken back when it is no longer loaded, rather than gathered anew on every load.
