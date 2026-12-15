#!/usr/bin/env python3
"""GTK 4's twin of zgx's scroll_feel example, for `linux_scroll_feel.py`: a
scrolled window filling its window over 400 rows 40 pixels tall, its
kinetic scrolling and overshoot as GTK has them by default, and where its
rows are drawn printed each frame they move (`SCROLL`, the frame's
CLOCK_MONOTONIC seconds and how far up the rows' top is, in pixels: the
adjustment's value, and past an end its overshoot too)."""
import gi

gi.require_version("Gtk", "4.0")
from gi.repository import Gtk  # noqa: E402

CSS = b"""
window, scrolledwindow { background: #1e1e1e; }
.even { background: #262a33; color: #e6e6e6; }
.odd { background: #2e333d; color: #e6e6e6; }
"""


def activate(app):
    window = Gtk.ApplicationWindow(application=app, title="scroll-feel")
    window.set_default_size(600, 500)
    provider = Gtk.CssProvider()
    provider.load_from_data(CSS)
    Gtk.StyleContext.add_provider_for_display(window.get_display(), provider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
    rows = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
    for i in range(400):
        label = Gtk.Label(label=f"Row {i}", xalign=0)
        label.set_size_request(-1, 40)
        label.add_css_class("even" if i % 2 == 0 else "odd")
        label.set_margin_start(0)
        rows.append(label)
    scrolled = Gtk.ScrolledWindow()
    scrolled.set_policy(Gtk.PolicyType.NEVER, Gtk.PolicyType.AUTOMATIC)
    scrolled.set_child(rows)
    last = [None]

    def tick(widget, clock):
        found, bounds = rows.compute_bounds(scrolled)
        if found:
            up = -bounds.get_y()
            if up != last[0]:
                last[0] = up
                print(f"SCROLL {clock.get_frame_time() / 1e6:.6f} {up:.3f}", flush=True)
        return True

    scrolled.add_tick_callback(tick)
    window.set_child(scrolled)
    window.present()
    print("ready", flush=True)


app = Gtk.Application(application_id="dev.zgx.ScrollFeelRef")
app.connect("activate", activate)
app.run([])
