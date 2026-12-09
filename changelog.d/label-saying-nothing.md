---
section: fixed
---
- **A button or menu item named by its text keeps that name at a composition's mount point** (zgx): a label filter passing nothing on (`View::filter_label`, which every mount point of a native tree or a named Rust view has) wrote an empty name over the one its text gave it, so assistive technology and `has('"Select All"')` found none. A label saying nothing now leaves it named by its content, as one without a label is.
