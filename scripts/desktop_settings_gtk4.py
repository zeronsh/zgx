#!/usr/bin/env python3
"""GTK 4's settings, for desktop_settings_smoke.py: a window titled
"gtk4 desktop settings" that prints its `Gtk.Settings` on one line
(`SETTINGS {...}`, JSON) at start and whenever one changes, then quits
after `argv[1]` seconds."""
import json
import sys

import gi

gi.require_version("Gtk", "4.0")
from gi.repository import GLib, Gtk  # noqa: E402

NAMES = ["gtk-double-click-time", "gtk-double-click-distance", "gtk-dnd-drag-threshold", "gtk-cursor-blink",
         "gtk-cursor-blink-time", "gtk-cursor-blink-timeout", "gtk-cursor-theme-name", "gtk-cursor-theme-size",
         "gtk-xft-antialias", "gtk-xft-hinting", "gtk-xft-hintstyle", "gtk-xft-rgba", "gtk-xft-dpi",
         "gtk-enable-animations", "gtk-enable-primary-paste", "gtk-application-prefer-dark-theme",
         "gtk-theme-name", "gtk-interface-color-scheme", "gtk-interface-contrast", "gtk-interface-reduced-motion",
         "gtk-font-name", "gtk-overlay-scrolling"]
shown = [None]


def report(*_):
    settings = Gtk.Settings.get_default()
    known = {p.name for p in settings.list_properties()}
    values = {}
    for name in NAMES:
        if name in known:
            value = settings.get_property(name)
            values[name] = value if isinstance(value, (bool, int, float, str, type(None))) else str(value)
    line = json.dumps(values, sort_keys=True)
    if line != shown[0]:
        print("SETTINGS " + line, flush=True)
        shown[0] = line
    return True


def activate(app):
    window = Gtk.ApplicationWindow(application=app, title="gtk4 desktop settings")
    window.set_default_size(480, 320)
    window.present()
    report()
    GLib.timeout_add(100, report)
    GLib.timeout_add_seconds(int(sys.argv[1]), app.quit)


app = Gtk.Application(application_id="dev.zgx.DesktopSettingsGtk4")
app.connect("activate", activate)
app.run([])
