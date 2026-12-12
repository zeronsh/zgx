---
section: added
---
- **Text has an `overflow_wrap`**, inherited, as CSS's `overflow-wrap`: `"break_word"` (the default, unchanged: a word too wide for its line breaks between characters, its min-content still its widest word), `"normal"` (the word overflows its line, a browser's default) and `"anywhere"` (its min-content one character). Luau `overflow_wrap = "normal"`, Odin `ui.overflow_wrap("normal")`. Text with `lines` or `truncate` still breaks between characters.
