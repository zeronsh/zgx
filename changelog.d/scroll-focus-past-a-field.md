---
section: fixed
---
- **A modal opened while a text field has focus lays its scroll view out at its own size from the start** (zgx): the field's blur drew it, laying the scene out before the effects holding the modal's styles had run, so the scroll view revealing the modal's first control saw no layout to wait for and laid out at once: its content was first 320 points wide (a scroll view's default) and a ref in it, or a spring following one, heard that before its own width. Zeron's segmented control in its project editor started its thumb narrower than the option and sprang back, as the editor opened and after a reload. The view now also waits while effects are still to run.
