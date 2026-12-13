---
section: fixed
---
- **Linux desktop settings are GTK 4's and follow a change live**: on X11 zgx now watches the XSETTINGS manager, so a change made by a settings daemon that signals no portal (XFCE's) reaches open windows at once, where before it waited for a window to be activated. It takes XSETTINGS' `Net/DoubleClickDistance` (a second click counts within that distance of the first, GTK's 5 without it, on Wayland too, where before it was 4 points), `Gtk/EnableAnimations`, and `Gtk/CursorThemeName` for its cursors, as GTK 4 does.
