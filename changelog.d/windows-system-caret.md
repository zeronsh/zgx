---
section: added
---
- **A hidden system caret at the focused editor's on Windows** (zgx-desktop): the window has Windows' caret where the editor's is, moved with it and gone when focus leaves, as a Win32 edit's and WPF's text box's window has, so tools that follow the text cursor from outside (`GetGUIThreadInfo`, the caret's location events) find it. zgx draws its own; the system's is never shown.
