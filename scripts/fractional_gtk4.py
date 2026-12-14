#!/usr/bin/env python3
"""GTK4's side of `fractional_scale_smoke.py`: the probe page's lines, block
and text (crates/zgx-desktop/examples/fractional_scale.rs) as GTK widgets on
white, its title saying the scale GTK draws at ("gtk4 scale=1.25"), kept
current as the window moves between outputs. Closes after `seconds`."""
import sys

import gi

gi.require_version("Gtk", "4.0")
from gi.repository import GLib, Gtk  # noqa: E402

STEPS = (20, 27, 34, 41)
CSS = b"""
window, fixed { background: #ffffff; }
.line { background: #000000; }
.words { color: #000000; font: 16px sans-serif; }
"""


def block(fixed, x, y, w, h):
    box = Gtk.Box()
    box.add_css_class("line")
    box.set_size_request(w, h)
    fixed.put(box, x, y)


def main():
    seconds = int(sys.argv[1]) if len(sys.argv) > 1 else 60
    app = Gtk.Application(application_id="dev.zgx.FractionalGtk4")

    def activate(app):
        provider = Gtk.CssProvider()
        provider.load_from_data(CSS)
        window = Gtk.ApplicationWindow(application=app, default_width=480, default_height=320)
        Gtk.StyleContext.add_provider_for_display(window.get_display(), provider,
                                                  Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
        fixed = Gtk.Fixed()
        for i, at in enumerate(STEPS):
            thick = 1 if i < 2 else 2
            block(fixed, 20, at, 200, thick)
            block(fixed, 220 + at, 20, thick, 40)
        block(fixed, 20, 70, 100, 40)
        words = Gtk.Label(label="Crisp text 0123 Hamburgefonstiv")
        words.add_css_class("words")
        fixed.put(words, 20, 130)
        window.set_child(fixed)

        def title(*_):
            surface = window.get_surface()
            scale = surface.get_scale() if surface and hasattr(surface, "get_scale") else window.get_scale_factor()
            window.set_title(f"gtk4 scale={scale:g}")
            print(f"GTK4 scale={scale:g} factor={window.get_scale_factor()}", flush=True)
            return True

        window.connect("realize", lambda *_: window.get_surface().connect("notify::scale", title))
        window.connect("notify::scale-factor", title)
        window.present()
        title()
        GLib.timeout_add(500, title)
        GLib.timeout_add_seconds(seconds, lambda: app.quit())

    app.connect("activate", activate)
    app.run([])


if __name__ == "__main__":
    main()
