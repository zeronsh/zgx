---
section: fixed
---
- **A composition committed into a Linux web page ends once, with its text** (zgx-desktop, `webkitgtk`): winit ends a preedit before it commits, and zgx passed that order on, so WebKitGTK ended the page's composition with no text (an editor saw its field emptied) and then inserted the text and ended it again. The preedit's end now waits on a one-shot GTK idle and a commit arriving meanwhile goes first, as GTK's own input methods do; Escape and focus loss cancel as before.
