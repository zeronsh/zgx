---
section: fixed
---
- **A composition committed into a Linux web page ends once, with its text** (zgx-desktop, `webkitgtk`): winit ends a preedit before it commits, and zgx passed that order on, so WebKitGTK ended the page's composition with no text (an editor saw its field emptied) and then inserted the text and ended it again. The preedit's end now waits on the UI thread to the end of its loop's turn, and a commit in the same turn goes first, as GTK's own input methods order them (an end held on GTK's thread instead raced the commit there, and a loaded machine still saw two ends); Escape and focus loss cancel as before.
