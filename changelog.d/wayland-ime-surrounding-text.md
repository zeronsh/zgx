---
section: fixed
---
- **Wayland input methods read the text around the caret, delete there, and open their candidates beside it** (zgx-desktop): a field tells the input method its line around the caret with every state it commits (text-input-v3's `set_surrounding_text`, and why it changed), and answers each update that commits, deletes or changes the composition, as GtkEntry and GtkTextView do, so Fcitx5 and IBus predict and convert again from what is typed; an input method's deletion around the caret is applied. The caret's rectangle is the whole pixels enclosing it at a fractional scale (it was up to half a pixel inside, the candidates over it), told again as an input method starts, and a popover's field keeps its fraction.
