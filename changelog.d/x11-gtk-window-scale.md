---
section: changed
---
- On X11 a window's scale is Chrome's: GTK's window scale (`GDK_SCALE`, else GNOME's `Gdk/WindowScalingFactor`) times the font DPI over 96 (GNOME's `Gdk/UnscaledDPI`, else `Xft/DPI`, else `Xft.dpi`), in 64ths. Before, zgx took `Xft.dpi` alone and drew at 1 on a desktop GNOME or `GDK_SCALE` scaled to 2, where Chrome and GTK drew at 2. `WINIT_X11_SCALE_FACTOR` still overrides it.
