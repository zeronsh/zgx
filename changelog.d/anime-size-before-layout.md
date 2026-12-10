---
section: fixed
---
- **An animation built before its target is laid out reads its size again** (zgx-script): an animation asked for its duration as its element mounts (in `on_mount`) read the element's width or height as zero, so `width` animated from 0 instead of from where it was. Such a read now gives the size the element was given (`w = 40`), or, sized by its content or parent, marks the build provisional, as a percentage of an unmeasured size already did.
