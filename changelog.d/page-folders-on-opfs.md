---
section: added
---
- **Kept folders work in a page.** `ui.open_folder` there gives a folder of the page's own in its origin's private file system (OPFS), named by its `name` (Odin's `file_name`), with no dialog; Luau's folder handles list, read, write and give its files, and a kept one (`remember`) is found again on a later visit, its grant in the page's storage. Odin gains `ui.list_folder` (on disk on the desktop) and keeps and finds a page's folders with `remember_folder` and `remembered_folder`, which were false there.
