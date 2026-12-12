---
section: changed
---
- **Lines break between ASCII characters where Chrome's do** (zgx, zgx-text, zgx-cosmic-text 0.20.1, new fork zgx-unicode-linebreak 0.1.5): a URL or path no longer breaks after each '/', nor "a!b", "x|y" or "}a" between them; a line breaks there only as Blink's table of ASCII pairs does. A path is still shaped in the pieces it was, from the shape cache.
