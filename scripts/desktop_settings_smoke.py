#!/usr/bin/env python3
"""The desktop's settings, zgx beside GTK 4, on X11 and Wayland.

Each backend runs a private session bus with a stand-in settings portal
(org.freedesktop.portal.Settings: Read, ReadOne, ReadAll and
SettingChanged) and, on X11, xsettingsd: non-default values of what a GNOME
or KDE user changes (colour scheme, accent, animations, double-click time
and distance, drag threshold, cursor blink, cursor theme and size, font
antialiasing, hinting and subpixel order, primary paste). The
desktop_settings example and desktop_settings_gtk4.py each print what they
took (`SETTINGS {...}`); the settings then change live (the portal signals
SettingChanged, xsettingsd rereads its file), with no window activated, and
each prints again. On X11 the pointer is moved over each window and the
cursor X shows there is read (XFixes).

It checks that zgx takes each setting and follows its live change: on X11
from the XSETTINGS alone (XFCE's, with no portal signalling), then the
colour scheme and accent from the portal; on Wayland from the portal. Where
GTK 4's Python bindings are installed it checks zgx against GTK 4 as well,
cursor included: GTK 4 on X11 takes the cursor theme but not its size.

    python3 scripts/desktop_settings_smoke.py target/debug/examples/desktop_settings --output out
"""
import argparse
import ctypes
import json
import os
import pathlib
import select
import signal
import subprocess
import time

from platform_smoke import private_runtime, stop, wait_for_wm

PORTAL = r'''
import json, signal, sys
from gi.repository import Gio, GLib

XML = """<node><interface name="org.freedesktop.portal.Settings">
  <method name="ReadAll"><arg type="as" direction="in"/><arg type="a{sa{sv}}" direction="out"/></method>
  <method name="ReadOne"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="v" direction="out"/></method>
  <method name="Read"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="v" direction="out"/></method>
  <signal name="SettingChanged"><arg type="s"/><arg type="s"/><arg type="v"/></signal>
  <property name="version" type="u" access="read"/>
</interface></node>"""
path = sys.argv[1]
state = {"conn": None, "settings": {}}

def load():
    out = {}
    for namespace, keys in json.load(open(path)).items():
        for key, (sig, value) in keys.items():
            out[(namespace, key)] = GLib.Variant(sig, tuple(value) if sig.startswith("(") else value)
    return out

def call(conn, sender, obj, iface, method, params, invocation):
    settings = state["settings"]
    if method == "ReadAll":
        (namespaces,) = params.unpack()
        result = {}
        for (namespace, key), value in settings.items():
            if not namespaces or any(namespace == n or (n.endswith("*") and namespace.startswith(n[:-1]))
                                     for n in namespaces):
                result.setdefault(namespace, {})[key] = value
        invocation.return_value(GLib.Variant("(a{sa{sv}})", (result,)))
        return
    value = settings.get(tuple(params.unpack()))
    if value is None:
        invocation.return_dbus_error("org.freedesktop.portal.Error.NotFound", "no such setting")
    elif method == "Read":
        invocation.return_value(GLib.Variant("(v)", (GLib.Variant("v", value),)))
    else:
        invocation.return_value(GLib.Variant("(v)", (value,)))

def reload():
    old, new = state["settings"], load()
    state["settings"] = new
    for (namespace, key), value in new.items():
        if old.get((namespace, key)) != value and state["conn"]:
            state["conn"].emit_signal(None, "/org/freedesktop/portal/desktop", "org.freedesktop.portal.Settings",
                                      "SettingChanged", GLib.Variant("(ssv)", (namespace, key, value)))
    print("PORTAL reloaded", flush=True)
    return True

def acquired(conn, name):
    state["conn"] = conn
    info = Gio.DBusNodeInfo.new_for_xml(XML).interfaces[0]
    conn.register_object("/org/freedesktop/portal/desktop", info, call, lambda *_: GLib.Variant("u", 2), None)
    print("PORTAL ready", flush=True)

state["settings"] = load()
GLib.unix_signal_add(GLib.PRIORITY_DEFAULT, signal.SIGHUP, reload)
Gio.bus_own_name(Gio.BusType.SESSION, "org.freedesktop.portal.Desktop", Gio.BusNameOwnerFlags.NONE,
                 acquired, None, None)
GLib.MainLoop().run()
'''

APPEARANCE = "org.freedesktop.appearance"
INTERFACE = "org.gnome.desktop.interface"
MOUSE = "org.gnome.desktop.peripherals.mouse"


def portal(live):
    return {
        APPEARANCE: {"color-scheme": ["u", 2 if live else 1],
                     "accent-color": ["(ddd)", [0.1, 0.2, 0.9] if live else [0.8, 0.1, 0.1]],
                     "contrast": ["u", 0], "reduced-motion": ["u", 0]},
        INTERFACE: {"enable-animations": ["b", live], "cursor-blink": ["b", True],
                    "cursor-blink-time": ["i", 1500 if live else 900], "cursor-blink-timeout": ["i", 6],
                    "cursor-theme": ["s", "Adwaita"], "cursor-size": ["i", 32 if live else 48],
                    "font-antialiasing": ["s", "rgba"], "font-hinting": ["s", "none" if live else "full"],
                    "font-rgba-order": ["s", "bgr"], "gtk-enable-primary-paste": ["b", False],
                    "text-scaling-factor": ["d", 1.0]},
        MOUSE: {"double-click": ["i", 400 if live else 650], "drag-threshold": ["i", 20 if live else 14]},
    }


def xsettings(live):
    return "\n".join([
        f"Net/DoubleClickTime {400 if live else 650}",
        f"Net/DoubleClickDistance {3 if live else 9}",
        f"Net/DndDragThreshold {20 if live else 14}",
        "Net/CursorBlink 1",
        f"Net/CursorBlinkTime {1500 if live else 900}",
        "Gtk/CursorBlinkTimeout 6",
        'Gtk/CursorThemeName "Adwaita"',
        f"Gtk/CursorThemeSize {32 if live else 48}",
        "Xft/Antialias 1", "Xft/Hinting 1",
        f'Xft/HintStyle "{"hintnone" if live else "hintfull"}"',
        'Xft/RGBA "bgr"',
        f"Gtk/EnableAnimations {1 if live else 0}",
        "Gtk/EnablePrimaryPaste 0",
        f'Net/ThemeName "{"Adwaita" if live else "Adwaita-dark"}"',
    ]) + "\n"


class CursorImage(ctypes.Structure):
    _fields_ = [("x", ctypes.c_short), ("y", ctypes.c_short), ("width", ctypes.c_ushort),
                ("height", ctypes.c_ushort), ("xhot", ctypes.c_ushort), ("yhot", ctypes.c_ushort),
                ("cursor_serial", ctypes.c_ulong), ("pixels", ctypes.c_void_p), ("atom", ctypes.c_ulong),
                ("name", ctypes.c_char_p)]


def cursor_shown(display):
    """The size and name of the cursor X shows now (XFixes)."""
    xlib = ctypes.CDLL("libX11.so.6")
    xfixes = ctypes.CDLL("libXfixes.so.3")
    xlib.XOpenDisplay.restype = ctypes.c_void_p
    xlib.XOpenDisplay.argtypes = [ctypes.c_char_p]
    xfixes.XFixesGetCursorImage.restype = ctypes.POINTER(CursorImage)
    xfixes.XFixesGetCursorImage.argtypes = [ctypes.c_void_p]
    dpy = xlib.XOpenDisplay(display.encode())
    if not dpy:
        return None
    try:
        image = xfixes.XFixesGetCursorImage(dpy)
        if not image:
            return None
        c = image.contents
        return {"size": [c.width, c.height], "name": c.name.decode() if c.name else None}
    finally:
        xlib.XCloseDisplay.argtypes = [ctypes.c_void_p]
        xlib.XCloseDisplay(dpy)


def cursor_sizes(theme, name="left_ptr"):
    """The nominal sizes an Xcursor file of `theme` holds images at."""
    path = pathlib.Path("/usr/share/icons", theme, "cursors", name)
    try:
        data = path.read_bytes()
    except OSError:
        return None
    if data[:4] != b"Xcur":
        return None
    count = int.from_bytes(data[12:16], "little")
    sizes = set()
    for i in range(count):
        kind, size, _ = (int.from_bytes(data[16 + 12 * i + 4 * j:20 + 12 * i + 4 * j], "little") for j in range(3))
        if kind == 0xfffd0002:
            sizes.add(size)
    return sorted(sizes)


def last_settings(text):
    lines = [line for line in text.splitlines() if line.startswith("SETTINGS ")]
    return json.loads(lines[-1][len("SETTINGS "):]) if lines else None


def run_client(args, env, name, command, client_env, backend, changes, restore):
    """What `name` took at start and after each of `changes` (a name and
    the change), with the cursor it shows on X11."""
    log_path = args.output / f"{backend}-{name}.log"
    out_path = args.output / f"{backend}-{name}.out"
    result = {}
    with log_path.open("w") as log, out_path.open("w") as out:
        client = subprocess.Popen(command, env=client_env, stdout=out, stderr=log)
        try:
            deadline = time.monotonic() + 20
            while last_settings(out_path.read_text()) is None:
                if time.monotonic() > deadline or client.poll() is not None:
                    return {"error": "no settings printed", "exit": client.poll()}
                time.sleep(.1)
            time.sleep(2)  # a portal read late, the first frame drawn
            for phase, change in [("start", None)] + changes:
                if change:
                    change()
                    time.sleep(3)
                result[phase] = last_settings(out_path.read_text())
                if backend == "x11":
                    result[f"cursor {phase}"] = pointer_over(env, name)
        finally:
            stop(client)
            restore()
    return result


def pointer_over(env, name):
    title = "zgx desktop settings" if name == "zgx" else "gtk4 desktop settings"
    found = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", title], env=env,
                           capture_output=True, text=True).stdout.split()
    if not found:
        return None
    geometry = subprocess.run(["xdotool", "getwindowgeometry", "--shell", found[0]], env=env,
                              capture_output=True, text=True).stdout
    g = dict(line.split("=", 1) for line in geometry.split() if "=" in line)
    # Off and back on, so the window sets its cursor again.
    subprocess.run(["xdotool", "mousemove", "1590", "990"], env=env)
    time.sleep(.3)
    subprocess.run(["xdotool", "mousemove", str(int(g["X"]) + int(g["WIDTH"]) // 2),
                    str(int(g["Y"]) + int(g["HEIGHT"]) // 2)], env=env)
    time.sleep(.5)
    return cursor_shown(env["DISPLAY"])


def session(args, backend, results):
    with private_runtime(f"zgx-settings-{backend}-") as private:
        env = dict(os.environ, XDG_RUNTIME_DIR=private)
        for key in ("WAYLAND_DISPLAY", "DISPLAY", "DBUS_SESSION_BUS_ADDRESS", "GDK_SCALE", "SWAYSOCK"):
            env.pop(key, None)
        processes = []

        def launch(label, command, **options):
            log = (args.output / f"{backend}-{label}.log").open("w")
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
            portal_file = pathlib.Path(private, "portal.json")
            portal_file.write_text(json.dumps(portal(False)))
            stand_in = launch("portal", ["/usr/bin/python3", "-c", PORTAL, str(portal_file)],
                              stdout=subprocess.PIPE, text=True)
            if not select.select([stand_in.stdout], [], [], 10)[0] or "ready" not in stand_in.stdout.readline():
                raise RuntimeError("the stand-in portal did not start")
            settings_daemon = None
            conf = pathlib.Path(private, "xsettingsd.conf")
            if backend == "x11":
                xvfb = launch("xvfb", ["Xvfb", "-r", "-noreset", "-displayfd", "1", "-screen", "0", "1600x1000x24",
                                       "-ac"], stdout=subprocess.PIPE, text=True)
                if not select.select([xvfb.stdout], [], [], 30)[0]:
                    raise RuntimeError("Xvfb startup timed out")
                env["DISPLAY"] = ":" + xvfb.stdout.readline().strip()
                launch("openbox", ["openbox"])
                wait_for_wm(env)
                conf.write_text(xsettings(False))
                settings_daemon = launch("xsettingsd", ["xsettingsd", "-c", str(conf)])
                time.sleep(.5)
            else:
                compositor = launch("weston", ["weston", "--backend=headless", "--renderer=pixman", "--width=1280",
                                               "--height=800", "--idle-time=0", "--no-config",
                                               "--socket=zgx-settings"])
                deadline = time.monotonic() + 10
                while not pathlib.Path(private, "zgx-settings").exists():
                    if time.monotonic() > deadline or compositor.poll() is not None:
                        raise RuntimeError("weston startup failed")
                    time.sleep(.05)
                env["WAYLAND_DISPLAY"] = "zgx-settings"

            def change_xsettings():
                conf.write_text(xsettings(True))
                settings_daemon.send_signal(signal.SIGHUP)

            def change_portal():
                portal_file.write_text(json.dumps(portal(True)))
                stand_in.send_signal(signal.SIGHUP)

            # On X11 the XSETTINGS alone first (XFCE's, with no portal
            # signalling), then the portal.
            changes = ([("xsettings changed", change_xsettings)] if settings_daemon else []) + [
                ("portal changed", change_portal)]

            def restore():
                portal_file.write_text(json.dumps(portal(False)))
                stand_in.send_signal(signal.SIGHUP)
                if settings_daemon:
                    conf.write_text(xsettings(False))
                    settings_daemon.send_signal(signal.SIGHUP)
                time.sleep(.5)

            clients = {"zgx": ([str(args.binary.resolve())],
                               dict(env, WINIT_UNIX_BACKEND=backend, ZGX_PROBE_SECONDS="25"))}
            if subprocess.run(["python3", "-c", "import gi; gi.require_version('Gtk', '4.0')"],
                              capture_output=True).returncode == 0:
                clients["gtk4"] = (["python3", str(pathlib.Path(__file__).with_name("desktop_settings_gtk4.py")), "20"],
                                   dict(env, GDK_BACKEND=backend))
            for name, (command, client_env) in clients.items():
                results[backend][name] = run_client(args, env, name, command, client_env, backend, changes, restore)
                print(f"{backend} {name}: {json.dumps(results[backend][name])}", flush=True)
        finally:
            for process in reversed(processes):
                stop(process)


def expected(backend, phase):
    """What zgx should take in `phase`: the live values once they changed."""
    live = phase != "start"
    portal_live = phase == "portal changed"
    return {"double_click_ms": 400 if live else 650,
            # GTK's distance either way of the first click (5 without one).
            "double_click_area": [6, 6] if backend == "x11" and live else [18, 18] if backend == "x11" else [10, 10],
            "drag_threshold": 20 if live else 14, "reduced_motion": not live,
            "blink_on_ms": 1000 if live else 600, "blink_off_ms": 500 if live else 300, "blink_timeout_s": 6,
            "scheme": "Light" if portal_live else "Dark",
            # The accent, as the selection takes it (0x66 alpha).
            "selection": [26, 51, 230, 102] if portal_live else [204, 26, 26, 102]}


def as_gtk(gtk):
    """GTK 4's settings in zgx's terms."""
    out = {"double_click_ms": gtk["gtk-double-click-time"],
           "double_click_area": [2 * gtk["gtk-double-click-distance"]] * 2,
           "drag_threshold": gtk["gtk-dnd-drag-threshold"], "reduced_motion": not gtk["gtk-enable-animations"],
           "blink_cycle_ms": gtk["gtk-cursor-blink-time"], "blink_timeout_s": gtk["gtk-cursor-blink-timeout"]}
    if gtk.get("gtk-interface-color-scheme") in (2, 3):
        out["scheme"] = "Dark" if gtk["gtk-interface-color-scheme"] == 2 else "Light"
    return out


def check(results):
    """The failed checks (empty when all pass)."""
    failures = []
    for backend in ("x11", "wayland"):
        zgx, gtk = results[backend].get("zgx"), results[backend].get("gtk4")
        if zgx is None:
            continue
        phases = ["start"] + (["xsettings changed"] if backend == "x11" else []) + ["portal changed"]
        for phase in phases:
            took = zgx.get(phase)
            if not took:
                failures.append(f"{backend} {phase}: zgx printed nothing ({zgx.get('error')})")
                continue
            for key, value in expected(backend, phase).items():
                if took.get(key) != value:
                    failures.append(f"{backend} {phase}: zgx {key} {took.get(key)}, expected {value}")
            if not gtk or not gtk.get(phase):
                continue
            mine = dict(took, blink_cycle_ms=took["blink_on_ms"] + took["blink_off_ms"])
            for key, value in as_gtk(gtk[phase]).items():
                if mine.get(key) != value:
                    failures.append(f"{backend} {phase}: zgx {key} {mine.get(key)}, GTK 4 {value}")
            if backend == "x11":
                cursor, gtk_cursor = zgx.get(f"cursor {phase}"), gtk.get(f"cursor {phase}")
                if not cursor or not gtk_cursor or cursor["size"] != gtk_cursor["size"]:
                    failures.append(f"x11 {phase}: zgx cursor {cursor}, GTK 4 {gtk_cursor}")
        if backend == "x11" and zgx.get("cursor start"):
            # Gtk/CursorThemeSize went from 48 to 32: the size stays.
            sizes = {json.dumps(zgx.get(f"cursor {phase}", {}).get("size")) for phase in phases}
            if len(sizes) != 1:
                failures.append(f"x11: zgx cursor size changed with Gtk/CursorThemeSize: {sorted(sizes)}")
    return failures


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=pathlib.Path, help="the desktop_settings example")
    parser.add_argument("--output", type=pathlib.Path, required=True)
    parser.add_argument("--only", choices=("x11", "wayland"))
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    themes = sorted(p.parent.name for p in pathlib.Path("/usr/share/icons").glob("*/cursors"))
    results = {"x11": {}, "wayland": {}, "cursor_themes": {t: cursor_sizes(t) for t in themes}}
    try:
        for backend in ("x11", "wayland"):
            if args.only in (None, backend):
                session(args, backend, results)
    finally:
        (args.output / "results.json").write_text(json.dumps(results, indent=1) + "\n")
    if not any(results[backend].get("zgx") for backend in ("x11", "wayland")):
        raise SystemExit("zgx ran on no backend")
    failures = check(results)
    for failure in failures:
        print("FAIL " + failure)
    if failures:
        raise SystemExit(f"{len(failures)} checks failed")
    print("desktop settings: all checks passed")


if __name__ == "__main__":
    main()
