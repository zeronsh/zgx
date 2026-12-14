---
section: fixed
---
- **Linux input methods hear what GTK tells them, and a composition stays in its field as focus leaves** (zgx-desktop): under IBus the caret told within a composition is its caret, a converted clause's too, and on X11 and Wayland a caret is told none wide, as GtkEntry and GtkTextView tell them; and IBus's commit-mode composition goes into the field losing focus, where IBus had committed it into the field focus went to. `scripts/linux_ime_survey.py` compares zgx with both GTK4 widgets key by key, under IBus on X11 and Fcitx5 on Wayland.
