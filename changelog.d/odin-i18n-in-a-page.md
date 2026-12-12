---
section: added
---
- **An Odin app's locale files load in a page** (`bindings/odin/web/build.sh`): the app's folder, its Odin source aside, is put in the page, and `ui.i18n` reads its folder from there by the path the app was built at (`#directory`) or one relative to the app's folder, as from the disk. The tasks example runs in a page; CI's headless Chrome smoke checks a message in English and in French.
