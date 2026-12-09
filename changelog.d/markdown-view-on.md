---
section: changed
---
- **A C app draws markdown nodes once it calls `zgx_markdown_view_on()`** (zgx-c, Odin): as an area's kinds work once the app enables the area, so an app that draws no markdown links no markdown parser. Linked always, pulldown-cmark's HTML-entity table cost every C app about 5,000 relocations as it started. Odin's `ui.markdown_view` calls it for you.
