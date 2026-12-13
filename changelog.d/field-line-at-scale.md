---
section: fixed
---
- **A text field's line is its text's at a device scale** (zgx): the editor measures a normal line at the scene's pixel scale, as its text node does and as Chrome rounds it. The caret is as tall as Chrome's and the line is centred where Chrome's is: a 16 px line of Geist was 21 points tall at every scale and is now 20.5 at 2x (41 device pixels). A field shown at a new scale measures its line again.
