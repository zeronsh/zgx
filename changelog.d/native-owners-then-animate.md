---
section: fixed
---
- **A native tree mounted while owners are on animates by id** (zgx-script `native`, zgx-c, Odin): a tree built before the app's first animation is built again as anime's engine comes, its named elements then anime's, but only one built with no owner was: with an owner on, `animate("#id")` moved nothing and `anime_get` read nil. A tree built while owners are on is now kept for the engine too.
- **Messages loaded on an interface end with it** (zgx-c, Odin): the thread's catalog (`zgx_i18n_load`, `ui.i18n`) held the runtime it was loaded on, so a headless interface's runtime, its states, effects and owners outlived `zgx_headless_free`, and the thread's next interface was built as if those owners were its. The catalog is now forgotten as that interface (or the app) ends.
