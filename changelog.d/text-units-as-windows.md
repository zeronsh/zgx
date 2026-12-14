---
section: changed
---
- **Narrator reads a text field's words as Win32's and WPF's**: a line break is a word of its own, and a text with no underline or strikethrough says so, as WinUI's TextBox does too (before, the word before a break took it, and the styles read as unknown). Measured against Win32's EDIT, WPF's TextBox and WinUI's TextBox by `windows_uia_survey.py`, which now reads each unit from the caret and the text's attributes, with WinUI 3 as a third reference; the vendored `accesskit_windows` (`ZGX_PATCH.md` item 14).
