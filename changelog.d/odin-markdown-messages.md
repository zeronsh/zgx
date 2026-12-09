---
section: added
---
- **Odin: markdown, messages and locales** (`bindings/odin`, zgx-c): `ui.markdown` and `markdown_view` show Markdown as Luau's do, its blocks read into typed Odin blocks; `ui.i18n` loads a catalog and `ui.t(key, …)` gives a message as a text state, so it can be a text part, a label or a placeholder and follows the locale. A copy handler (`SelectionCopy`) hears the ids of the elements it copies.
