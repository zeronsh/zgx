---
section: fixed
---
- **GNOME's Large Text grows text once on X11**: where the session's XSETTINGS give a font DPI, GNOME's `text-scaling-factor` no longer scales the theme's text sizes, because GNOME's settings daemon already multiplies the DPI by it and the window's scale takes that, as Chrome's does. Large Text (1.25) grew themed text 1.56 times; it now grows 1.25, as Chrome's does.
