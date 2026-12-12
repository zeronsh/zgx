---
section: changed
---
- **Tab into a single-line field selects its text**, as AppKit's, GTK's, a Win32 dialog's and a browser's fields do, and so does an assistive technology moving focus there (VoiceOver, Orca; not UI Automation, whose SetFocus leaves a Win32 or WPF edit's caret). A press places the caret and a program's focus keeps it, as before; a text area keeps its caret. Before, Tab kept the field's caret where it had been.
