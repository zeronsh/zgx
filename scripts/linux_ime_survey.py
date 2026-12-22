#!/usr/bin/env python3
"""What an input method does in zgx's entry and text view beside GTK4's
GtkEntry and GtkTextView, on Linux, key by key.

    cargo build -p zgx-desktop --example atspi_text
    python3 scripts/linux_ime_survey.py target/debug/examples/atspi_text --output DIR [--arm x11-ibus ...]

Arms, each a private session (Xvfb, openbox, D-Bus, the AT-SPI bus):
  x11-ibus        IBus with `linux_ime_survey/survey_engine.py`, an engine that
                  composes alike for every app and writes every call an
                  input context makes of it (cursor location, surrounding
                  text, focus, reset); GTK4 through its IBus module, zgx
                  through its IBus client (`ibus.rs`)
  wayland-fcitx5  Sway (on the X display) with Fcitx5's Pinyin as the input
                  method, both apps on Wayland's text-input-v3; each app's
                  protocol is its own `WAYLAND_DEBUG` trace
The GTK4 window is `atspi_text_survey.py --run-gtk4`, the same fields named
alike. Fields are focused by a click where AT-SPI says they are; keys go
through xdotool. After each key it records both fields' text and caret
(AT-SPI), what went between the app and the input method since the last
key, and at the keys that show a composition a screenshot.

Writes DIR/<arm>/<app>.json and the screenshots, and prints the comparison
(`--compare DIR` again later). Not a check: nothing fails on a difference,
only on a survey that couldn't run."""
import argparse
import json
import os
import pathlib
import re
import select
import shutil
import subprocess
import sys
import tempfile
import time

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from sway_host import sway_config  # noqa: E402
ENTRY = "Hello world. Second sentence here."
FIELDS = ("Survey entry", "Survey text view")
# Where the caret goes in each field before its keys (AT-SPI's
# `SetCaretOffset`; keys sent just after the click went to GTK's input
# method before its focus): after "Hello ", and after "Second" on the text
# view's second line (as the macOS survey's).
CARET = {"Survey entry": 6, "Survey text view": 26}

# (label, keys, screenshot): the survey engine's keys (its docstring).
IBUS_STEPS = [
    ("type n", ["n"], False), ("type i", ["i"], False), ("type h", ["h"], False), ("type o", ["o"], False),
    ("type n", ["n"], True), ("left in the composition", ["Left"], True), ("space converts", ["space"], True),
    ("return commits", ["Return"], False), ("q deletes before the caret", ["q"], False),
    ("type k", ["k"], False), ("type a", ["a"], True), ("escape cancels", ["Escape"], False),
    ("type k", ["k"], False), ("type a", ["a"], False), ("focus leaves", ["focus-other"], True),
]
PINYIN_STEPS = [
    ("type n", ["n"], False), ("type i", ["i"], False), ("type h", ["h"], False), ("type a", ["a"], False),
    ("type o", ["o"], True), ("left in the composition", ["Left"], True), ("right", ["Right"], False),
    ("1 takes the first candidate", ["1"], False), ("type 1", ["1"], False), ("period after a digit", ["period"], False),
    ("period again", ["period"], False), ("type x", ["x"], False), ("type i", ["i"], True),
    ("escape cancels", ["Escape"], False), ("type n", ["n"], False), ("type i", ["i"], False),
    ("focus leaves", ["focus-other"], True),
]


class Session:
    """A private X display with a window manager and the AT-SPI bus, on
    the D-Bus session this process runs in (`dbus-run-session`)."""

    def __init__(self, out):
        import gi
        gi.require_version("Atspi", "2.0")
        from gi.repository import Atspi, Gio, GLib
        self.Atspi, self.GLib = Atspi, GLib
        self.out = out
        self.owned = []
        self.runtime = tempfile.mkdtemp(prefix="zgx-ime-survey-")
        os.chmod(self.runtime, 0o700)
        env = self.env = dict(os.environ)
        for name in ("WAYLAND_DISPLAY", "AT_SPI_BUS_ADDRESS", "NO_AT_BRIDGE", "GTK_A11Y", "IBUS_ADDRESS", "XMODIFIERS",
                     "GTK_IM_MODULE", "QT_IM_MODULE", "SWAYSOCK", "ZGX_IME", "WAYLAND_DEBUG"):
            env.pop(name, None)
        xvfb = self.launch("xvfb", ["Xvfb", "-r", "-noreset", "-displayfd", "1", "-screen", "0", "1400x1000x24", "-ac"],
                           stdout=subprocess.PIPE, text=True)
        if not select.select([xvfb.stdout], [], [], 30)[0]:
            raise RuntimeError("Xvfb never started")
        env.update(DISPLAY=":" + xvfb.stdout.readline().strip(), XDG_RUNTIME_DIR=self.runtime, WINIT_X11_SCALE_FACTOR="1",
                   XDG_CONFIG_HOME=self.runtime + "/config", XDG_CACHE_HOME=self.runtime + "/cache",
                   XDG_DATA_HOME=self.runtime + "/data", GSETTINGS_BACKEND="memory", GSK_RENDERER="cairo",
                   LANG="C.UTF-8")
        self.launch("openbox", ["openbox"])
        from platform_smoke import wait_for_wm
        wait_for_wm(env)
        self.launch("a11y-bus", ["/usr/libexec/at-spi-bus-launcher", "--launch-immediately", "--a11y=1"],
                    start_new_session=True)
        session = Gio.bus_get_sync(Gio.BusType.SESSION, None)
        deadline = time.monotonic() + 10
        while True:
            try:
                session.call_sync("org.a11y.Bus", "/org/a11y/bus", "org.freedesktop.DBus.Properties", "Set",
                                  GLib.Variant("(ssv)", ("org.a11y.Status", "IsEnabled", GLib.Variant("b", True))),
                                  None, Gio.DBusCallFlags.NO_AUTO_START, 2000, None)
                address = session.call_sync("org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus", "GetAddress", None, None,
                                            Gio.DBusCallFlags.NO_AUTO_START, 2000, None).unpack()[0]
                break
            except GLib.Error:
                if time.monotonic() > deadline:
                    raise
                time.sleep(.05)
        env["AT_SPI_BUS_ADDRESS"] = address
        os.environ["AT_SPI_BUS_ADDRESS"] = address
        Atspi.init()

    def launch(self, name, command, env=None, **kwargs):
        log = (self.out / (name + ".log")).open("a")
        process = subprocess.Popen(command, env=env or self.env, stderr=log, stdout=kwargs.pop("stdout", log), **kwargs)
        self.owned.append(process)
        return process

    def xdo(self, *parts, env=None):
        subprocess.run(["xdotool", *map(str, parts)], env=env or self.env, check=True, capture_output=True)

    def close(self):
        for process in reversed(self.owned):
            if process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    process.kill()
        shutil.rmtree(self.runtime, ignore_errors=True)

    def pump(self):
        context = self.GLib.MainContext.default()
        while context.pending():
            context.iteration(False)

    def fields(self, pid):
        """The app's survey fields by name, once AT-SPI shows them."""
        found = {}

        def visit(node, depth):
            if node is None or depth > 40:
                return
            node.clear_cache()
            if node.get_name() in FIELDS and "Text" in node.get_interfaces():
                found[node.get_name()] = node
            for index in range(node.get_child_count()):
                visit(node.get_child_at_index(index), depth + 1)
        desktop = self.Atspi.get_desktop(0)
        for index in range(desktop.get_child_count()):
            child = desktop.get_child_at_index(index)
            if child is not None and child.get_process_id() == pid:
                visit(child, 0)
        return found

    def state(self, node):
        Text = self.Atspi.Text
        node.clear_cache()
        try:
            return dict(text=Text.get_text(node, 0, -1), caret=Text.get_caret_offset(node),
                        focused=node.get_state_set().contains(self.Atspi.StateType.FOCUSED))
        except Exception as error:
            return dict(error=f"{type(error).__name__}: {error}")


class IBusArm:
    name = "x11-ibus"
    steps = IBUS_STEPS

    def __init__(self, session):
        self.session = session
        env = session.env
        env.update(XMODIFIERS="@im=ibus", GTK_IM_MODULE="ibus", IBUS_ENABLE_SYNC_MODE="0", GDK_BACKEND="x11")
        memconf = next(p for p in (shutil.which("ibus-memconf"), "/usr/libexec/ibus-memconf", "/usr/lib/ibus/ibus-memconf",
                                   "/usr/lib/x86_64-linux-gnu/ibus/ibus-memconf") if p and os.access(p, os.X_OK))
        subprocess.run(["gsettings", "set", "org.freedesktop.ibus.general", "use-system-keyboard-layout", "true"],
                       env=env, check=False)
        session.launch("ibus-daemon", ["ibus-daemon", "--replace", "--cache=none", "--panel=disable",
                                       "--emoji-extension=disable", "--config=" + memconf, "--verbose"],
                       start_new_session=True)
        deadline = time.monotonic() + 20
        while subprocess.run(["ibus", "address"], env=env, capture_output=True, text=True).stdout.strip() in ("", "(null)"):
            if time.monotonic() > deadline:
                raise RuntimeError("IBus never started")
            time.sleep(.1)
        self.log = session.out / "x11-ibus" / "engine.jsonl"
        self.log.parent.mkdir(parents=True, exist_ok=True)
        engine = session.launch("survey-engine", [sys.executable, str(HERE / "linux_ime_survey" / "survey_engine.py"),
                                                  str(self.log)], stdout=subprocess.PIPE, text=True)
        if not select.select([engine.stdout], [], [], 20)[0]:
            raise RuntimeError("the survey engine never registered")
        deadline = time.monotonic() + 20
        while subprocess.run(["ibus", "engine"], env=env, capture_output=True, text=True).stdout.strip() != "survey":
            subprocess.run(["ibus", "engine", "survey"], env=env, capture_output=True)
            if time.monotonic() > deadline:
                raise RuntimeError("IBus never took the survey engine")
            time.sleep(.2)
        self.offset = 0

    def app_env(self, app):
        return dict(self.session.env)

    def window(self, pid):
        """The app's X window and its origin on the screen."""
        found = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(pid)], env=self.session.env,
                               capture_output=True, text=True).stdout.split()
        for window in found:
            geometry = subprocess.run(["xdotool", "getwindowgeometry", "--shell", window], env=self.session.env,
                                      capture_output=True, text=True).stdout
            values = dict(line.split("=", 1) for line in geometry.split() if "=" in line)
            if int(values.get("WIDTH", 0)) > 200:
                return window, (int(values["X"]), int(values["Y"]))
        return None

    def traffic(self):
        """The engine's calls since last asked."""
        text = self.log.read_text() if self.log.exists() else ""
        new, self.offset = text[self.offset:], len(text)
        return [json.loads(line) for line in new.splitlines() if line.strip()]

    def key(self, name, window):
        # XTEST, to the focused window: GTK drops sent (synthetic) keys.
        self.session.xdo("key", "--clearmodifiers", name)

    def screenshot(self, path):
        subprocess.run(["import", "-window", "root", f"{path}.png"], env=self.session.env, check=False)


class WaylandFcitxArm:
    name = "wayland-fcitx5"
    steps = PINYIN_STEPS

    def __init__(self, session):
        self.session = session
        env = session.env
        private = session.runtime
        profile = pathlib.Path(private, "config/fcitx5/profile")
        profile.parent.mkdir(parents=True, exist_ok=True)
        profile.write_text("[Groups/0]\nName=Default\nDefault Layout=us\nDefaultIM=pinyin\n\n[Groups/0/Items/0]\n"
                           "Name=keyboard-us\nLayout=\n\n[Groups/0/Items/1]\nName=pinyin\nLayout=\n\n[GroupOrder]\n0=Default\n")
        config = pathlib.Path(private, "sway.conf")
        sway_config(config, "xwayland disable\nseat seat0 fallback true\noutput * mode 1200x800\ndefault_border none\n"
                          "for_window [title=\".*survey.*\"] fullscreen enable\n")
        env.update(WLR_BACKENDS="x11", WLR_X11_OUTPUTS="1", WLR_RENDERER="pixman")
        compositor = session.launch("sway", ["sway", "--unsupported-gpu", "--config", str(config)])
        deadline = time.monotonic() + 15
        while True:
            sockets = list(pathlib.Path(private).glob("sway-ipc*.sock"))
            displays = [p for p in pathlib.Path(private).glob("wayland-*") if p.suffix != ".lock"]
            if sockets and displays:
                break
            if time.monotonic() > deadline or compositor.poll() is not None:
                raise RuntimeError("Sway failed")
            time.sleep(.05)
        self.wayland = dict(env, WAYLAND_DISPLAY=displays[0].name, SWAYSOCK=str(sockets[0]))
        deadline = time.monotonic() + 8
        while True:
            tree = subprocess.check_output(["xwininfo", "-root", "-tree"], env=env, text=True)
            match = re.search(r'(0x[0-9a-f]+) "wlroots - X11-1".*1200x800', tree)
            if match:
                break
            if time.monotonic() > deadline:
                raise RuntimeError("Sway's window missing")
            time.sleep(.05)
        self.host = match.group(1)
        session.xdo("windowfocus", "--sync", self.host)
        native = dict(self.wayland)
        native.pop("DISPLAY", None)
        ime = session.launch("fcitx5", ["fcitx5", "-D", "--disable=xcb"], env=native, start_new_session=True)
        deadline = time.monotonic() + 15
        while subprocess.run(["fcitx5-remote", "--check"], env=self.wayland, capture_output=True).returncode:
            if time.monotonic() > deadline or ime.poll() is not None:
                raise RuntimeError("Fcitx5 never started")
            time.sleep(.1)
        self.protocol = None
        self.offset = 0

    def app_env(self, app):
        # GTK's own text-input-v3 module, as on a Wayland desktop.
        env = dict(self.wayland, WAYLAND_DEBUG="1", GDK_BACKEND="wayland", WINIT_UNIX_BACKEND="wayland",
                   GTK_IM_MODULE="wayland")
        env.pop("DISPLAY", None)
        return env

    def window(self, pid):
        # Fullscreen on Sway's one output, the host window's top left.
        return self.host, (0, 0)

    def traffic(self):
        text = self.protocol.read_text(errors="replace") if self.protocol and self.protocol.exists() else ""
        new, self.offset = text[self.offset:], len(text)
        lines = [line.strip() for line in new.splitlines() if "text_input_v3" in line]
        return [re.sub(r"^\[\s*[\d.]+\]\s*", "", line) for line in lines]

    def key(self, name, window):
        # XTEST to Sway's host window, which has the X focus: wlroots' X11
        # backend reads the server's keys, not sent events.
        self.session.xdo("key", "--clearmodifiers", name)

    def start_pinyin(self):
        subprocess.run(["fcitx5-remote", "-s", "pinyin"], env=self.wayland, check=False)
        subprocess.run(["fcitx5-remote", "-o"], env=self.wayland, check=False)

    def screenshot(self, path):
        subprocess.run(["grim", f"{path}.png"], env=self.wayland, check=False)


def run_app(session, arm, app, binary, out):
    """One app through the arm's keys, in each field."""
    env = arm.app_env(app)
    if app == "zgx":
        command = [str(binary)]
    else:
        command = [sys.executable, str(HERE / "atspi_text_survey.py"), "--run-gtk4"]
    stderr = out / f"{app}.stderr"
    with stderr.open("w") as log:
        process = subprocess.Popen(command, env=env, stdout=log, stderr=log)
    if isinstance(arm, WaylandFcitxArm):
        arm.protocol, arm.offset = stderr, 0
    report = dict(app=app, arm=arm.name, fields=[])
    try:
        deadline = time.monotonic() + 60
        while len(fields := session.fields(process.pid)) < len(FIELDS):
            if time.monotonic() > deadline or process.poll() is not None:
                raise RuntimeError(f"{app}: no survey fields on AT-SPI")
            time.sleep(.3)
        time.sleep(1.5)
        deadline = time.monotonic() + 20
        while not (placed := arm.window(process.pid)):
            if time.monotonic() > deadline:
                raise RuntimeError(f"{app}: no window")
            time.sleep(.2)
        window, origin = placed
        Atspi = session.Atspi

        def click(name):
            node = session.fields(process.pid)[name]
            box = Atspi.Component.get_extents(node, Atspi.CoordType.WINDOW)
            x, y = origin[0] + box.x + min(box.width // 2, 60), origin[1] + box.y + min(box.height // 2, 12)
            if isinstance(arm, WaylandFcitxArm):
                session.xdo("mousemove", "--window", arm.host, x, y, "click", 1)
            else:
                session.xdo("mousemove", x, y, "click", 1)
            time.sleep(.6)
            return dict(x=box.x, y=box.y, width=box.width, height=box.height)

        def states():
            now = session.fields(process.pid)
            return {name: session.state(node) for name, node in now.items()}
        for name in FIELDS:
            other = next(f for f in FIELDS if f != name)
            field = dict(field=name, box=click(name))
            node = session.fields(process.pid)[name]
            session.Atspi.Text.set_caret_offset(node, CARET[name])
            time.sleep(.4)
            field["caret placed"] = session.state(node).get("caret")
            if isinstance(arm, WaylandFcitxArm):
                arm.start_pinyin()
            time.sleep(.8)
            arm.traffic()
            field["before"] = states()
            field["steps"] = []
            for index, (label, keys, shoot) in enumerate(arm.steps):
                for key in keys:
                    if key == "focus-other":
                        field["other box"] = click(other)
                    else:
                        arm.key(key, window)
                time.sleep(.9)
                session.pump()
                step = dict(step=label, states=states(), traffic=arm.traffic())
                if shoot:
                    shot = out / f"{app}-{FIELDS.index(name)}-{index:02d}"
                    arm.screenshot(shot)
                    step["screenshot"] = shot.name
                field["steps"].append(step)
            report["fields"].append(field)
            # Back as it was for the next field: the app restarts per arm
            # only, so the other field's caret starts where the keys put it.
            click(name)
            arm.key("Escape", window)
            time.sleep(.3)
    except Exception as error:
        report["error"] = f"{type(error).__name__}: {error}"
    finally:
        if process.poll() is None:
            process.terminate()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
    (out / f"{app}.json").write_text(json.dumps(report, indent=1, ensure_ascii=False) + "\n")
    return report


def describe_traffic(arm, traffic):
    if arm == "x11-ibus":
        parts = []
        for call in traffic:
            kind = call.get("call")
            if kind == "key":
                continue
            if kind == "cursor_location":
                parts.append("cursor " + ",".join(map(str, call["rect"])))
            elif kind == "surrounding":
                parts.append(f"surrounding {call['text']!r}@{call['cursor']}/{call['anchor']}")
            elif kind == "sent":
                parts.append("sent " + ",".join(f"{k}={v}" for k, v in call.items() if k not in ("t", "call")))
            else:
                parts.append(kind + (f" {call.get('composing')!r}" if call.get("composing") else ""))
        return parts
    # Wayland: the text-input requests and events, numbers kept.
    return [re.sub(r"zwp_text_input_v3[@#]\d+\.", "", line) for line in traffic]


def compare(root):
    for arm in sorted(p.name for p in root.iterdir() if p.is_dir()):
        reports = {}
        for app in ("gtk4", "zgx"):
            path = root / arm / f"{app}.json"
            if path.exists():
                reports[app] = json.loads(path.read_text())
        print(f"\n######## {arm}")
        for app, report in reports.items():
            if "error" in report:
                print(f"{app}: {report['error']}")
        for name in FIELDS:
            print(f"\n===== {name}")
            fields = {app: next((f for f in r.get("fields", []) if f["field"] == name), {}) for app, r in reports.items()}
            for app, f in fields.items():
                before = f.get("before", {}).get(name, {})
                print(f"   {app}: box {f.get('box')} caret {before.get('caret')}")
            count = max((len(f.get("steps", [])) for f in fields.values()), default=0)
            for i in range(count):
                label = next((f["steps"][i]["step"] for f in fields.values() if len(f.get("steps", [])) > i), "?")
                print(f"-- {label}")
                for app, f in fields.items():
                    if len(f.get("steps", [])) <= i:
                        continue
                    step = f["steps"][i]
                    shown = {k: (v.get("text"), v.get("caret")) for k, v in step["states"].items()}
                    mine = shown.get(name, (None, None))
                    print(f"   {app}: {mine[0]!r} @{mine[1]}" + (f" other {shown[[k for k in shown if k != name][0]]}" if label == "focus leaves" and len(shown) > 1 else ""))
                    for part in describe_traffic(arm, step["traffic"]):
                        print(f"      {part}")
            # Wayland: GTK tells the text around the caret with every state
            # it commits; the steps where zgx didn't.
            if arm.startswith("wayland") and {"gtk4", "zgx"} <= fields.keys():
                told = {app: [any("set_surrounding_text" in line for line in s["traffic"]) for s in f.get("steps", [])]
                        for app, f in fields.items()}
                missing = [fields["gtk4"]["steps"][i]["step"] for i, gtk in enumerate(told["gtk4"])
                           if gtk and not (i < len(told["zgx"]) and told["zgx"][i])]
                print(f"   surrounding text told: gtk4 at {sum(told['gtk4'])} steps, zgx at {sum(told['zgx'])};"
                      f" not by zgx where gtk4 told it: {', '.join(missing) or 'none'}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("zgx", type=pathlib.Path, nargs="?", help="the atspi_text example")
    parser.add_argument("--output", type=pathlib.Path, required=True)
    parser.add_argument("--arm", action="append", choices=["x11-ibus", "wayland-fcitx5"])
    parser.add_argument("--compare", action="store_true", help="only compare an earlier --output")
    parser.add_argument("--session", action="store_true", help=argparse.SUPPRESS)
    args = parser.parse_args()
    args.output = args.output.resolve()
    if args.compare:
        return compare(args.output)
    if not args.session:
        env = dict(os.environ)
        for name in ("AT_SPI_BUS_ADDRESS", "DBUS_SESSION_BUS_ADDRESS", "DISPLAY", "WAYLAND_DISPLAY"):
            env.pop(name, None)
        args.output.mkdir(parents=True, exist_ok=True)
        for arm in args.arm or ["x11-ibus", "wayland-fcitx5"]:
            # A session each: its own display, bus and input method.
            command = [sys.executable, str(pathlib.Path(__file__).resolve()), str(args.zgx.resolve()),
                       "--output", str(args.output), "--arm", arm, "--session"]
            subprocess.run(["dbus-run-session", "--", *command], env=env)
        return compare(args.output)
    arm_name = args.arm[0]
    out = args.output / arm_name
    out.mkdir(parents=True, exist_ok=True)
    session = Session(out)
    try:
        arm = (IBusArm if arm_name == "x11-ibus" else WaylandFcitxArm)(session)
        for app in ("gtk4", "zgx"):
            run_app(session, arm, app, args.zgx, out)
    except Exception as error:
        (out / "error.txt").write_text(f"{type(error).__name__}: {error}\n")
        raise
    finally:
        session.close()


if __name__ == "__main__":
    main()
