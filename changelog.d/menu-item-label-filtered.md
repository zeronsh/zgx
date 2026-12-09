---
section: fixed
---
- **A menu item a composition reaches draws its label** (zgx): a label filter at a mount point (`View::filter_label`, which every composed element with an id gets) was given no label of its own at a menu item, whose label is its kind's, so passing its own on it drew an empty text and was named by nothing. The filter is now given the item's label.
