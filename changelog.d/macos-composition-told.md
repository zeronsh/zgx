---
section: fixed
---
- **VoiceOver hears what an input method is composing** (macOS): while Japanese or Pinyin composes in a text field or text area, its accessible value is the text as it shows, the composition in place of the selection, and its selection the input method's in the composition, as NSTextField's and NSTextView's are. Before, the value and selection stayed the committed text's until the commit, so VoiceOver read nothing of the composition. A reader's selection set meanwhile lands in the committed text. Other platforms still keep the composition out of the value, as a Win32 edit and a GtkEntry do.
