---
section: fixed
---
- **Chinese punctuation is typed as the input method wrote it on macOS** (zgx-desktop): Pinyin inserts its "。" and "，" with nothing composed, which winit dropped, so the key typed the layout's "." and ",". The key now types what the input method inserted for it, and text inserted without a key (the Character Viewer, dictation) is committed.
