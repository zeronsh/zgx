---
section: added
---
- **Odin: folders kept past a run, and downloads asked about**: `ui.remember_folder(folder, file)` keeps the platform's grant to a folder the person picked (a bookmark on macOS, which follows it moved or renamed) in a file of the app's, `ui.remembered_folder(file)` finds it on a later run (renewing a stale grant), and `ui.forget_folder` drops it, as Luau's `remember`, `ui.remembered_folder` and `folder:forget()`; C has `zgx_folder_grant`, `zgx_folder_resolve` and `zgx_folder_release`. `ui.ask_download(d)` shows the save dialog suggesting the download's name and saves it there, as Luau's `d:ask`. Headless tests answer save dialogs in a folder (`ui.answer_saves_in`) and make downloads (`ui.test_download`).
