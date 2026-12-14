---
section: changed
---
- **Text fields edit as each platform's own do**, read from GTK's and WPF's source and Chrome's settings:
  - **On Windows a double-clicked word takes the spaces after it** (not a line break), and a drag after it goes by such words, as Win32's and WPF's fields (`GetWordRange`) and Chrome's there (`selectTrailingWhitespaceEnabled`) do.
  - **On Linux undo takes typing back a word at a time**, as GTK's text history joins it: a space typed after a word, and a forward delete reaching a space after letters, begins a step. macOS and Windows still undo a whole run, as AppKit and WPF do.
  - **Insert types over what follows, off macOS**, as GTK's and WPF's fields do: a line's end, a selection, a tab and a paste are typed as without it; the caret is a light block over what the next key replaces, and the run undoes as one step.
  - **Ctrl+Insert, Shift+Insert and Shift+Delete copy, paste and cut on Linux too**, as GTK binds them (Windows took them already).
  - **The context menu has GTK's Delete on Linux, and Win32's Undo and Delete on Windows**, Select All a group apart; macOS keeps AppKit's.
