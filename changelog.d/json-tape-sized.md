---
section: performance
---
- **`ui.json.decode` makes its tape once** (zgx-script): the flat tape a document is read onto is made with room for all of it, its values counted from the text's `,` `:` `[` `{` and its strings' bytes no more than the text's. It no longer grows as it reads, which for an app's bundled data copied it a dozen times over.
