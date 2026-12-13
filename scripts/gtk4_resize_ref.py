#!/usr/bin/env python3
"""GTK 4's twin of the `resize_ref` example (crates/zgx-desktop), for
scripts/live_resize_probe.py: a 220-pixel sidebar of 16 labels and a
wrapping text view, edged in red 8 pixels wide at the right and bottom.
Prints `PAINT <monotonic>` after each frame it paints."""
import os
import sys
import time

import gi

gi.require_version("Gtk", "4.0")
from gi.repository import GLib, Gtk  # noqa: E402

WORDS = ["window", "resize", "frame", "edge", "content", "follows", "the", "pointer", "as", "native",
         "text", "wraps", "again"]
CSS = b"""
.side { background: #e8e8ed; }
.side label { color: #3c3c43; font-size: 13px; }
textview, textview text { background: #1e1e1e; color: #ffffff; font-size: 14px; }
.edge { background: #ff0000; }
"""


def main():
    Gtk.init()
    provider = Gtk.CssProvider()
    provider.load_from_data(CSS, -1)
    window = Gtk.Window(title="resize-ref")
    window.set_default_size(800, 500)
    # Under Wayland GTK draws its own title bar and shadow: none, as the
    # window manager's frame is none there either.
    if os.environ.get("GDK_BACKEND") == "wayland":
        window.set_decorated(False)
    Gtk.StyleContext.add_provider_for_display(window.get_display(), provider,
                                              Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
    side = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
    side.add_css_class("side")
    side.set_size_request(220, -1)
    for n in range(1, 17):
        label = Gtk.Label(label=f"Item {n}", xalign=0)
        label.set_margin_start(16)
        side.append(label)
    text = Gtk.TextView(editable=False, cursor_visible=False, wrap_mode=Gtk.WrapMode.WORD_CHAR)
    for margin in ("left", "right", "top", "bottom"):
        getattr(text, f"set_{margin}_margin")(16)
    text.get_buffer().set_text("\n\n".join(
        " ".join(WORDS[(n * 7 + w * 3) % 13] for w in range(60)) + "." for n in range(14)))
    scroll = Gtk.ScrolledWindow(hexpand=True, vexpand=True)
    scroll.set_child(text)
    right = Gtk.Box()
    right.set_size_request(8, -1)
    right.add_css_class("edge")
    row = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, vexpand=True)
    for child in (side, scroll, right):
        row.append(child)
    bottom = Gtk.Box()
    bottom.set_size_request(-1, 8)
    bottom.add_css_class("edge")
    outer = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
    outer.append(row)
    outer.append(bottom)
    window.set_child(outer)

    def painted(_clock):
        sys.stdout.write(f"PAINT {time.monotonic():.4f}\n")
        sys.stdout.flush()

    window.connect("realize", lambda w: w.get_frame_clock().connect("after-paint", painted))
    window.connect("close-request", lambda w: sys.exit(0))
    window.present()
    GLib.MainLoop().run()


if __name__ == "__main__":
    main()
