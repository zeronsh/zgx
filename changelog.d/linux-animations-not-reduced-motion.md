---
section: changed
---
- **GNOME's `enable-animations` and `reduced-motion` are told apart** (zgx-desktop): `SystemPreferences::reduced_motion` is true when either asks for less motion, as before, but turning animations back on no longer clears the accessibility setting `reduced-motion`, and on X11 XSETTINGS' `Gtk/EnableAnimations` comes first, as GTK 4 takes it.
