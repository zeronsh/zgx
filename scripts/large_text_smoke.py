#!/usr/bin/env python3
"""GNOME's Large Text on X11, zgx beside Chrome: the text grows once.

GNOME's text size (`text-scaling-factor`, Large Text 1.25) reaches an X11
session twice: in XSETTINGS, where gsd-xsettings multiplies `Xft/DPI` and
`Gdk/UnscaledDPI` by it, and in the settings portal. Chrome takes it from
the DPI alone, as its whole scale (1.25), so its text is 1.25 times as wide.
zgx's scale takes the same DPI (Chrome's rule), and the portal's factor
must not scale its text again (1.5625).

Each case runs a private session bus with a stand-in settings portal giving
the factor, Xvfb and Openbox, and xsettingsd with GNOME's settings for it,
then shows the fractional_scale example's themed text (`--themed-text`,
the theme's `font.size.md`) and a page of text in Chrome. The width of each
one's ink in its window, in device pixels, under Large Text over its width
without must be Chrome's, within 3%, at a window scale of 1 and of 2.

    python3 scripts/large_text_smoke.py target/debug/examples/fractional_scale --output out
"""
import argparse
import json
import os
import pathlib
import re
import select
import shutil
import subprocess
import time

from PIL import Image

from platform_smoke import private_runtime, stop, wait_for_wm

PORTAL = r'''
import sys
from gi.repository import Gio, GLib

XML = """<node><interface name="org.freedesktop.portal.Settings">
  <method name="ReadOne"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="v" direction="out"/></method>
  <method name="Read"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="v" direction="out"/></method>
  <signal name="SettingChanged"><arg type="s"/><arg type="s"/><arg type="v"/></signal>
  <property name="version" type="u" access="read"/>
</interface></node>"""
factor = GLib.Variant("d", float(sys.argv[1]))

def call(conn, sender, path, iface, method, params, invocation):
    if tuple(params.unpack()) != ("org.gnome.desktop.interface", "text-scaling-factor"):
        invocation.return_dbus_error("org.freedesktop.portal.Error.NotFound", "no such setting")
        return
    if method == "Read":
        invocation.return_value(GLib.Variant("(v)", (GLib.Variant("v", factor),)))
    else:
        invocation.return_value(GLib.Variant("(v)", (factor,)))

def acquired(conn, name):
    info = Gio.DBusNodeInfo.new_for_xml(XML).interfaces[0]
    conn.register_object("/org/freedesktop/portal/desktop", info, call,
                         lambda *_: GLib.Variant("u", 2), None)
    print("PORTAL ready", flush=True)

Gio.bus_own_name(Gio.BusType.SESSION, "org.freedesktop.portal.Desktop", Gio.BusNameOwnerFlags.NONE,
                 acquired, None, None)
GLib.MainLoop().run()
'''

PAGE = """<!doctype html><html><head><meta charset="utf-8"><title>chrome large text</title><style>
html, body { margin: 0; background: #fff; }
p { position: absolute; margin: 0; left: 20px; top: 20px; font: 14px sans-serif; color: #000; white-space: nowrap; }
</style></head><body><p>Large Text Hamburgefonstiv 0123</p></body></html>"""

# (name, window scale, text factor): XSETTINGS as gsd-xsettings sets them,
# Xft/DPI holding both, Gdk/UnscaledDPI the factor alone.
CASES = [("scale 1", 1, 1.0), ("scale 1, Large Text", 1, 1.25),
         ("scale 2", 2, 1.0), ("scale 2, Large Text", 2, 1.25)]


def xsettings(window_scale, factor):
    dpi = round(96 * factor * 1024)
    return (f"Gdk/WindowScalingFactor {window_scale}\nXft/DPI {dpi * window_scale}\n"
            f"Gdk/UnscaledDPI {dpi}\n")


def ink_width(path):
    """The width of the last line of ink in a window's shot, in device
    pixels: the page's text, below anything a browser shows above it (an
    infobar)."""
    picture = Image.open(path).convert("L")
    w, h = picture.size
    pixels = picture.load()
    rows = [y for y in range(h) if any(pixels[x, y] < 128 for x in range(w))]
    if not rows:
        return 0
    top = rows[-1]
    while top - 1 in rows:
        top -= 1
    columns = [x for x in range(w) if any(pixels[x, y] < 128 for y in range(top, rows[-1] + 1))]
    return columns[-1] - columns[0] + 1


def window_of(env, *search):
    found = subprocess.run(["xdotool", "search", "--onlyvisible", *search], env=env, capture_output=True, text=True)
    return found.stdout.split()[0] if found.returncode == 0 and found.stdout.strip() else None


def measure(args, case, window_scale, factor):
    row = {}
    with private_runtime("zgx-large-text-") as private:
        env = dict(os.environ, XDG_RUNTIME_DIR=private)
        for key in ("WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS", "GDK_SCALE", "GDK_DPI_SCALE",
                    "WINIT_X11_SCALE_FACTOR"):
            env.pop(key, None)
        processes = []
        slug = re.sub(r"[^a-z0-9]+", "-", case.lower()).strip("-")

        def launch(label, command, **options):
            log = (args.output / f"{slug}-{label}.log").open("w")
            child = subprocess.Popen(command, env=options.pop("env", env), stdout=options.pop("stdout", log),
                                     stderr=log, **options)
            processes.append(child)
            return child

        try:
            bus = launch("dbus", ["dbus-daemon", "--session", "--nofork", "--print-address=1"],
                         stdout=subprocess.PIPE, text=True)
            if not select.select([bus.stdout], [], [], 10)[0]:
                raise RuntimeError("dbus-daemon startup timed out")
            env["DBUS_SESSION_BUS_ADDRESS"] = bus.stdout.readline().strip()
            portal = launch("portal", ["/usr/bin/python3", "-c", PORTAL, str(factor)], stdout=subprocess.PIPE, text=True)
            if not select.select([portal.stdout], [], [], 10)[0] or "ready" not in portal.stdout.readline():
                raise RuntimeError("the stand-in portal did not start")
            xvfb = launch("xvfb", ["Xvfb", "-r", "-noreset", "-displayfd", "1", "-screen", "0", "1600x1000x24", "-ac"],
                          stdout=subprocess.PIPE, text=True)
            if not select.select([xvfb.stdout], [], [], 30)[0]:
                raise RuntimeError("Xvfb startup timed out")
            env["DISPLAY"] = ":" + xvfb.stdout.readline().strip()
            launch("openbox", ["openbox"])
            wait_for_wm(env)
            config = pathlib.Path(private, "xsettingsd.conf")
            config.write_text(xsettings(window_scale, factor))
            launch("xsettingsd", ["xsettingsd", "-c", str(config)])
            daemon_log = args.output / f"{slug}-xsettingsd.log"
            deadline = time.monotonic() + 10
            while "Took ownership" not in daemon_log.read_text():
                if time.monotonic() > deadline:
                    raise RuntimeError("xsettingsd took no selection")
                time.sleep(.05)
            page = pathlib.Path(private, "page.html")
            page.write_text(PAGE)
            clients = {"zgx": ([str(args.binary.resolve()), "--smoke-test", "--themed-text"],
                               dict(env, WINIT_UNIX_BACKEND="x11", ZGX_PROBE_SECONDS="30"))}
            if args.chrome:
                clients["chrome"] = ([args.chrome, "--ozone-platform=x11", "--no-sandbox", "--disable-gpu",
                                      "--disable-dev-shm-usage", "--no-first-run", "--no-default-browser-check",
                                      "--test-type", "--password-store=basic", f"--user-data-dir={private}/chrome",
                                      f"--app=file://{page}"], env)
            for name, (command, client_env) in clients.items():
                client = launch(name, command, env=client_env)
                try:
                    deadline = time.monotonic() + 20
                    window = None
                    while window is None:
                        window = (window_of(env, "--pid", str(client.pid)) if name == "zgx"
                                  else window_of(env, "--name", "chrome large text"))
                        if window is None:
                            if time.monotonic() > deadline or client.poll() is not None:
                                raise RuntimeError(f"{name}'s window did not appear")
                            time.sleep(.1)
                    time.sleep(2)
                    shot = args.output / f"{slug}-{name}.png"
                    subprocess.check_call(["import", "-window", window, str(shot)], env=env)
                    row[name] = ink_width(shot)
                finally:
                    stop(client)
        finally:
            for process in reversed(processes):
                stop(process)
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=pathlib.Path, help="the fractional_scale example")
    parser.add_argument("--output", type=pathlib.Path, required=True)
    parser.add_argument("--chrome", default=shutil.which("google-chrome") or shutil.which("chrome"))
    parser.add_argument("--explore", action="store_true", help="report only")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    widths = {}
    for case, window_scale, factor in CASES:
        widths[case] = measure(args, case, window_scale, factor)
        print(f"{case}: ink widths {widths[case]}", flush=True)
    growth = {}
    for scale in (1, 2):
        base, large = widths[f"scale {scale}"], widths[f"scale {scale}, Large Text"]
        growth[scale] = {name: round(large[name] / base[name], 4) for name in base if base[name] and large.get(name)}
        print(f"Large Text at {scale}: grows {growth[scale]}", flush=True)
    (args.output / "result.json").write_text(json.dumps({"widths": widths, "growth": growth}, indent=1) + "\n")
    if args.explore:
        return
    for scale, grew in growth.items():
        # Each measured something: a window of text, not an empty one.
        assert all(widths[f"scale {scale}"].values()), widths
        expected = grew.get("chrome", 1.25)
        assert abs(grew["zgx"] / expected - 1) < .03, (scale, grew, "zgx's text grows unlike Chrome's")
        if args.chrome and abs(grew["chrome"] / 1.25 - 1) >= .03:
            print(f"NOTE: Chrome's text grew {grew['chrome']} at {scale}, not 1.25", flush=True)
    print("PASS: under GNOME's Large Text on X11, zgx's text grows once, as Chrome's does")


if __name__ == "__main__":
    main()
