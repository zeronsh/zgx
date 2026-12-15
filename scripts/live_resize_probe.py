#!/usr/bin/env python3
"""Live resize on Linux, against GTK 4: a window manager's own resize drag
(Openbox's Alt and right button on X11; on Wayland, headless Sway
resizing a floating window by command at the same pace, captured with
grim)
of a window edged in red at the right and bottom (the `resize_ref` example,
a sidebar and wrapping text, or its GTK 4 twin scripts/gtk4_resize_ref.py;
the `resize_probe` example, red on every side, works too), its edges
captured as it moves.

    python3 scripts/live_resize_probe.py --app target/release/examples/resize_ref --output out
    python3 scripts/live_resize_probe.py --gtk --wayland --output out

The drag grows the window by 400 x 200 over 1.5 s (eased, 120 moves a
second), holds 0.3 s and shrinks it back over 1.5 s. Through it a capture
thread reads the window's rows and columns at 60% of its size, over and
over: each capture is the window's extent then and where its red edge ends.
Reported per phase: distinct captures and size changes a second, captures
whose red edge is not at the window's edge (content behind the frame, or
past it) or missing (a blank or stale frame), the app's own frames a second
(zgx's present log, GTK's frame clock) and its CPU over the drag. `--check`
fails where the app draws more than 1.3 frames a size as it shrinks (the
`resize-presents` probe, linux_smokes.py, which drags at `--rate 30` so a
debug build draws each size before the next: a frame again for each
uncovering drew 1.7 frames a size in a release build at 120 moves a
second, but only 1.01 to 1.08 in a debug one, which can't keep up)."""
import argparse
import ctypes
import json
import os
import pathlib
import re
import select
import statistics
import subprocess
import threading
import time

from platform_smoke import private_runtime, stop
from sway_host import openbox_command, sway_config, wait_for_openbox

LEG, HOLD, RATE, GROW = 1.5, 0.3, 120, (400, 200)
EDGE = 8

xlib = ctypes.CDLL("libX11.so.6")
xtst = ctypes.CDLL("libXtst.so.6")
xlib.XInitThreads()
xlib.XOpenDisplay.restype = ctypes.c_void_p
xlib.XOpenDisplay.argtypes = [ctypes.c_char_p]
xlib.XDefaultRootWindow.restype = ctypes.c_ulong
xlib.XDefaultRootWindow.argtypes = [ctypes.c_void_p]
xlib.XGetImage.restype = ctypes.c_void_p
xlib.XGetImage.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int, ctypes.c_int, ctypes.c_uint,
                           ctypes.c_uint, ctypes.c_ulong, ctypes.c_int]
xlib.XDestroyImage.argtypes = [ctypes.c_void_p]
xlib.XGetGeometry.argtypes = [ctypes.c_void_p, ctypes.c_ulong] + [ctypes.c_void_p] * 7
xlib.XTranslateCoordinates.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_ulong, ctypes.c_int,
                                       ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p]
xlib.XKeysymToKeycode.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
xlib.XFlush.argtypes = [ctypes.c_void_p]
xlib.XSync.argtypes = [ctypes.c_void_p, ctypes.c_int]
xtst.XTestFakeMotionEvent.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_ulong]
xtst.XTestFakeButtonEvent.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]
xtst.XTestFakeKeyEvent.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]


class XImage(ctypes.Structure):
    _fields_ = [("width", ctypes.c_int), ("height", ctypes.c_int), ("xoffset", ctypes.c_int),
                ("format", ctypes.c_int), ("data", ctypes.c_void_p), ("byte_order", ctypes.c_int),
                ("bitmap_unit", ctypes.c_int), ("bitmap_bit_order", ctypes.c_int), ("bitmap_pad", ctypes.c_int),
                ("depth", ctypes.c_int), ("bytes_per_line", ctypes.c_int), ("bits_per_pixel", ctypes.c_int)]


# A window resized between asking its size and reading it answers BadMatch:
# that capture is skipped, the process not ended.
ERRORS = [0]
HANDLER = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p)(
    lambda _d, _e: ERRORS.__setitem__(0, ERRORS[0] + 1) or 0)
xlib.XSetErrorHandler(HANDLER)


def pixels(display, window, x, y, w, h):
    """The pixels of a rectangle as (r, g, b) tuples, row by row; None when
    it no longer lies in the window."""
    image = xlib.XGetImage(display, window, x, y, w, h, 0xFFFFFFFF, 2)
    if not image:
        return None
    try:
        info = XImage.from_address(image)
        out = []
        for row in range(h):
            data = ctypes.string_at(info.data + row * info.bytes_per_line, w * 4)
            out.extend((data[i + 2], data[i + 1], data[i]) for i in range(0, w * 4, 4))
        return out
    finally:
        xlib.XDestroyImage(image)


def geometry(display, window):
    root, x, y, w, h, border, depth = (ctypes.c_ulong(), ctypes.c_int(), ctypes.c_int(), ctypes.c_uint(),
                                       ctypes.c_uint(), ctypes.c_uint(), ctypes.c_uint())
    if not xlib.XGetGeometry(display, window, *(ctypes.byref(v) for v in (root, x, y, w, h, border, depth))):
        return None
    return w.value, h.value


def red(p):
    return p[0] > 200 and p[1] < 70 and p[2] < 70


def green(p):
    return p[1] > 200 and p[0] < 70 and p[2] < 70


def edge(line, extent):
    """Where the red edge ends along `line` (the window's `extent` long):
    (gap to the window's edge, red run), (-1, 0) with none in the last 80."""
    for at in range(extent - 1, max(-1, extent - 81), -1):
        if red(line[at]):
            run = 0
            while at - run >= 0 and red(line[at - run]):
                run += 1
            return extent - 1 - at, run
    return -1, 0


class Capture(threading.Thread):
    """Captures the window over and over until stopped. On X11 `window` is
    the app's own, read through Xlib; on Wayland (`grim_env`) headless
    Sway's output, read through grim, where the app lies at the top left on
    green and its extent is where green begins."""

    def __init__(self, display_name=None, window=None, grim_env=None):
        super().__init__(daemon=True)
        self.display = xlib.XOpenDisplay(display_name.encode()) if display_name else None
        self.window, self.grim_env, self.rows, self.running = window, grim_env, [], True

    def grab(self):
        """The output as (width, height, rgb bytes)."""
        data = subprocess.run(["grim", "-t", "ppm", "-"], env=self.grim_env, capture_output=True).stdout
        if not data.startswith(b"P6"):
            return None
        header = data.split(b"\n", 3)
        w, h = map(int, header[1].split())
        return w, h, header[3]

    def extent(self, shot=None):
        if self.grim_env is None:
            return geometry(self.display, self.window)
        shot = shot or self.grab()
        if not shot:
            return None
        width, height, data = shot
        at = lambda x, y: tuple(data[(y * width + x) * 3:(y * width + x) * 3 + 3])
        # From inside the window out: its border, left and top, is green too.
        w = next((x for x in range(100, width) if green(at(x, 100))), width)
        h = next((y for y in range(100, height) if green(at(100, y))), height)
        return w, h

    def lines(self, w, h):
        if self.grim_env is None:
            return (pixels(self.display, self.window, 0, h * 6 // 10, w, 1),
                    pixels(self.display, self.window, w * 6 // 10, 0, 1, h),
                    pixels(self.display, self.window, 0, h * 3 // 10, w, 1))
        return None

    def run(self):
        while self.running:
            t = time.monotonic()
            if self.grim_env is None:
                size = self.extent()
                if not size or min(size) < 50:
                    continue
                w, h = size
                across, down, text = self.lines(w, h)
            else:
                shot = self.grab()
                size = shot and self.extent(shot)
                if not size or min(size) < 50:
                    continue
                w, h = size
                width, _, data = shot
                at = lambda x, y: tuple(data[(y * width + x) * 3:(y * width + x) * 3 + 3])
                across = [at(x, h * 6 // 10) for x in range(w)]
                down = [at(w * 6 // 10, y) for y in range(h)]
                text = data[(h * 3 // 10) * width * 3:(h * 3 // 10) * width * 3 + w * 3]
            if not across or not down or not text:
                continue
            self.rows.append((t, w, h, *edge(across, w), *edge(down, h), hash(bytes(text) if isinstance(text, bytes) else tuple(text))))


class Sway:
    """Sway's IPC socket (i3's protocol: RUN_COMMAND), commands answered in
    turn, as the resize needs them 120 times a second."""

    def __init__(self, path):
        import socket
        self.socket = socket.socket(socket.AF_UNIX)
        self.socket.connect(path)

    def run(self, command):
        import struct
        payload = command.encode()
        self.socket.sendall(b"i3-ipc" + struct.pack("=II", len(payload), 0) + payload)
        header = b""
        while len(header) < 14:
            header += self.socket.recv(14 - len(header))
        length = struct.unpack("=I", header[6:10])[0]
        body = b""
        while len(body) < length:
            body += self.socket.recv(length - len(body))
        return body


def sway_resize(sway, size):
    """Sway resizing a floating window by command (`resize set`), eased out
    by `GROW` and back at the drag's pace: a seat's pointer pressed through
    the IPC on the window's border doesn't start a resize in headless Sway."""
    sized = lambda k: "resize set width %d px height %d px" % (size[0] + round(GROW[0] * k), size[1] + round(GROW[1] * k))
    ease = lambda t: t * t * (3 - 2 * t)
    start = time.monotonic()
    while (t := time.monotonic() - start) < 2 * LEG + HOLD:
        k = ease(t / LEG) if t < LEG else 1 if t < LEG + HOLD else 1 - ease((t - LEG - HOLD) / LEG)
        sway.run(sized(k))
        time.sleep(max(0, start + (int(t * RATE) + 1) / RATE - time.monotonic()))
    sway.run(sized(0))
    return start


def cpu(pid):
    fields = pathlib.Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")


def window_named(env, title, timeout=20):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        found = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", f"^{title}$"], env=env,
                               capture_output=True, text=True).stdout.split()
        if found:
            return int(found[0])
        time.sleep(.1)
    raise RuntimeError(f"no window named {title}")


def drag(display, origin, corner):
    """Openbox's resize: Alt and the right button held from just inside the
    window's bottom-right corner (`origin` + `corner`, root coordinates),
    the pointer eased out and back."""
    alt = xlib.XKeysymToKeycode(display, 0xFFE9)
    button = 3
    at = lambda k: (origin[0] + corner[0] + round(GROW[0] * k), origin[1] + corner[1] + round(GROW[1] * k))
    ease = lambda t: t * t * (3 - 2 * t)
    xtst.XTestFakeMotionEvent(display, -1, *at(0), 0)
    xlib.XSync(display, 0)
    time.sleep(.2)
    xtst.XTestFakeKeyEvent(display, alt, 1, 0)
    xtst.XTestFakeButtonEvent(display, button, 1, 0)
    xlib.XSync(display, 0)
    start = time.monotonic()
    while (t := time.monotonic() - start) < 2 * LEG + HOLD:
        k = ease(t / LEG) if t < LEG else 1 if t < LEG + HOLD else 1 - ease((t - LEG - HOLD) / LEG)
        xtst.XTestFakeMotionEvent(display, -1, *at(k), 0)
        xlib.XFlush(display)
        time.sleep(max(0, start + (int(t * RATE) + 1) / RATE - time.monotonic()))
    xtst.XTestFakeMotionEvent(display, -1, *at(0), 0)
    xtst.XTestFakeButtonEvent(display, button, 0, 0)
    xtst.XTestFakeKeyEvent(display, alt, 0, 0)
    xlib.XSync(display, 0)
    return start


def phase(rows, paints, a, b):
    """One phase's numbers, from `rows` (captures) and `paints` (the app's
    frames) between `a` and `b` (seconds from the drag's start)."""
    rows = [r for r in rows if a <= r[0] < b]
    if len(rows) < 2:
        return {"captures": len(rows)}
    distinct = sum(1 for x, y in zip(rows, rows[1:]) if (x[1], x[2], x[7]) != (y[1], y[2], y[7]))
    sizes = sum(1 for x, y in zip(rows, rows[1:]) if (x[1], x[2]) != (y[1], y[2]))
    gaps = [y[0] - x[0] for x, y in zip(rows, rows[1:])]
    off = [r for r in rows if r[3] > 0 or r[5] > 0]
    missing = [r for r in rows if r[3] < 0 or r[5] < 0]
    wide = [r for r in rows if r[3] == 0 and r[5] == 0 and (abs(r[4] - EDGE) > 2 or abs(r[6] - EDGE) > 2)]
    return {
        "captures": len(rows), "capture_ms_p50": round(statistics.median(gaps) * 1000, 1),
        "distinct_per_s": round(distinct / (b - a), 1), "sizes_per_s": round(sizes / (b - a), 1),
        "app_frames_per_s": round(sum(1 for p in paints if a <= p < b) / (b - a), 1),
        "edge_behind": len(off), "edge_behind_max_px": max([max(r[3], r[5]) for r in off], default=0),
        "edge_missing": len(missing), "edge_partial": len(wide),
        "examples": [tuple(round(v, 3) if isinstance(v, float) else v for v in r[:7]) for r in (off + missing + wide)[:6]],
    }


def main():
    global RATE
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--app", type=pathlib.Path)
    parser.add_argument("--gtk", action="store_true")
    parser.add_argument("--wayland", action="store_true")
    parser.add_argument("--output", type=pathlib.Path, required=True)
    parser.add_argument("--label", default="run")
    parser.add_argument("--title", default="resize-ref")
    parser.add_argument("--rate", type=int, default=RATE, help="pointer moves (Sway resizes) a second")
    parser.add_argument("--check", action="store_true",
                        help="fail where the app presents more than 1.3 frames a size as it shrinks, or none")
    args = parser.parse_args()
    RATE = args.rate
    args.output.mkdir(parents=True, exist_ok=True)
    processes = []
    with private_runtime("zgx-resize-") as private:
        env = dict(os.environ, XDG_RUNTIME_DIR=private, XDG_CONFIG_HOME=private + "/config",
                   XDG_DATA_HOME=private + "/data", XDG_CACHE_HOME=private + "/cache")
        for key in ("DISPLAY", "WAYLAND_DISPLAY", "SWAYSOCK"):
            env.pop(key, None)

        def launch(name, cmd, environment=None, **kw):
            with (args.output / f"{args.label}-{name}.log").open("w") as log:
                child = subprocess.Popen(cmd, env=environment or env, stderr=kw.pop("stderr", log),
                                         stdout=kw.pop("stdout", log), **kw)
            processes.append(child)
            return child

        try:
            native = dict(env)
            if args.wayland:
                env.update(WLR_BACKENDS="headless", WLR_RENDERER="pixman", WLR_LIBINPUT_NO_DEVICES="1")
                config = pathlib.Path(private, "sway.conf")
                sway_config(config, "xwayland disable\nseat seat0 fallback true\noutput * mode 1400x900\n"
                            "output * bg #00ff00 solid_color\ndefault_border none\n"
                            "default_floating_border pixel 6\n"
                            + "".join(f"client.{k} #00ff00 #00ff00 #00ff00 #00ff00 #00ff00\n"
                                      for k in ("focused", "focused_inactive", "unfocused")) +
                            "for_window [all] floating enable, move position 0 0\n")
                launch("sway", ["sway", "--unsupported-gpu", "--config", str(config)])
                deadline = time.monotonic() + 10
                while True:
                    sockets = list(pathlib.Path(private).glob("sway-ipc*.sock"))
                    displays = [p for p in pathlib.Path(private).glob("wayland-*") if p.suffix != ".lock"]
                    if sockets and displays:
                        break
                    if time.monotonic() > deadline:
                        raise RuntimeError("Sway startup timeout")
                    time.sleep(.05)
                env.update(SWAYSOCK=str(sockets[0]), WAYLAND_DISPLAY=displays[0].name)
                native = dict(env, WINIT_UNIX_BACKEND="wayland", GDK_BACKEND="wayland")
            else:
                x = launch("xvfb", ["Xvfb", "-r", "-noreset", "-displayfd", "1", "-screen", "0", "1600x1000x24", "-ac"],
                           stdout=subprocess.PIPE, text=True)
                assert select.select([x.stdout], [], [], 10)[0]
                env["DISPLAY"] = ":" + x.stdout.readline().strip()
                openbox = launch("openbox", openbox_command(args.output))
                wait_for_openbox(env, args.output, openbox)
                native = dict(env, WINIT_UNIX_BACKEND="x11", GDK_BACKEND="x11")
            command = ([os.environ.get("PYTHON", "python3"), str(pathlib.Path(__file__).with_name("gtk4_resize_ref.py"))]
                       if args.gtk else [str(args.app.resolve())])
            if not args.gtk:
                native["ZGX_PRESENT_LOG"] = "1"
            app = launch("app", command, native, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
            paints, lines = [], []

            def read():
                for line in app.stdout:
                    now = time.monotonic()
                    lines.append(line)
                    if line.startswith("PAINT") or re.search(r"\b(present|render)\b", line):
                        paints.append(now)

            threading.Thread(target=read, daemon=True).start()
            if args.wayland:
                time.sleep(3)
                capture = Capture(grim_env=env)
            else:
                display = xlib.XOpenDisplay(env["DISPLAY"].encode())
                root = xlib.XDefaultRootWindow(display)
                target = window_named(env, args.title)
                subprocess.run(["xdotool", "windowmove", "--sync", str(target), "20", "40"], env=env)
                time.sleep(2)
                origin = ctypes.c_int(), ctypes.c_int()
                child = ctypes.c_ulong()
                xlib.XTranslateCoordinates(display, target, root, 0, 0, ctypes.byref(origin[0]),
                                           ctypes.byref(origin[1]), ctypes.byref(child))
                capture = Capture(env["DISPLAY"], target)
            size = capture.extent()
            if not size or size[0] >= 1400:
                if args.wayland:
                    subprocess.run(["grim", str(args.output / f"{args.label}-screen.png")], env=env)
                raise RuntimeError(f"the window could not be captured: {size}")
            capture.start()
            time.sleep(.5)
            cpu0 = cpu(app.pid)
            if args.wayland:
                # The corner of the window's border (6 wide), the window's content at (6, 6).
                start = sway_resize(Sway(env["SWAYSOCK"]), (size[0] - 6, size[1] - 6))
            else:
                start = drag(display, (origin[0].value, origin[1].value), (size[0] - 12, size[1] - 12))
            used = cpu(app.pid) - cpu0
            took = time.monotonic() - start
            time.sleep(.5)
            capture.running = False
            capture.join(5)
            rows = [(r[0] - start, *r[1:]) for r in capture.rows]
            marks = [p - start for p in paints]
            result = {
                "label": args.label, "app": "gtk4" if args.gtk else str(args.app.name),
                "display": "wayland" if args.wayland else "x11", "renderer": os.environ.get("ZGX_RENDERER", "auto"),
                "gsk_renderer": os.environ.get("GSK_RENDERER", "default"),
                "start_size": size, "largest": max(((r[1], r[2]) for r in rows), default=None),
                "cpu_ms": round(used * 1000), "cpu_percent": round(used / took * 100, 1),
                "x_errors": ERRORS[0],
                "grow": phase(rows, marks, 0.02, LEG), "shrink": phase(rows, marks, LEG + HOLD + 0.02, 2 * LEG + HOLD),
            }
            (args.output / f"{args.label}.json").write_text(json.dumps(result, indent=1) + "\n")
            (args.output / f"{args.label}-rows.txt").write_text("".join(f"{r}\n" for r in rows))
            (args.output / f"{args.label}-app-out.log").write_text("".join(lines[-4000:]))
            print(json.dumps(result))
            if args.check:
                shrink = result["shrink"]
                sizes, frames = shrink.get("sizes_per_s", 0), shrink.get("app_frames_per_s", 0)
                if sizes < RATE / 2:
                    raise SystemExit(f"the drag resized the window {sizes} times a second: not a resize")
                if frames > 1.3 * sizes:
                    raise SystemExit(f"{frames} frames a second for {sizes} sizes as it shrank: frames for no new size")
        finally:
            for child in reversed(processes):
                stop(child)


if __name__ == "__main__":
    main()
