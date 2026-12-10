---
section: fixed
---
- **An app's font loaded from bytes draws in place of a system font of the same family** (zgx-text, zgx-cosmic-text 0.19.17): when an app installs a family the system also has (`FontData::install`), its own faces are drawn, as CSS's `@font-face` hides a local font of that name. Before, fontdb took the system's face, which loads first, and at a weight the app's faces lacked the system face of that weight won outright. A generic family (`sans-serif`) still resolves to the system's font, and characters the app's font lacks still fall back. A face not variable in weight, asked for at several weights (bold text in an app's regular face), is loaded once.
