---
section: performance
---
- **A face's legacy kerning pairs are read at a third of the cost** (zgx-harfrust): the glyph sets of a `kern` pair table, made at the first run that applies it, are set page by page instead of looking up each glyph's page: 6.4 M instructions to 2.0 M for the face a chat feed's start kerns with, 2.4% of that start.
