#!/usr/bin/env python3
"""Fractional scaling end to end, zgx beside Chrome and GTK4.

Wayland: an owned Sway with two outputs, 1000x750 scaled 1.25 and 1200x900
scaled 1.5 (both 800x600 logical). The fractional_scale example, fullscreen
on the first, must hear `wp_fractional_scale_v1.preferred_scale(150)`, set
its viewport's destination to 800x600 and commit a 1000x750 buffer (never a
buffer scale above 1): it draws at the output's own scale, which Sway then
shows pixel for pixel. Moved to the second output, it hears 180 and commits
1200x900. On both, every line of whole logical pixels in grim's shot of the
output is black and white only, no grey across it: a frame drawn at 2 and
scaled down would blur each line over a pixel's grey. Chrome
(`--ozone-platform=wayland`) and GTK4 (where installed) are measured the
same way and reported beside it.

X11 (Xvfb and Openbox, no compositor): the scale each of the three takes
from `Xft.dpi` set with xrdb, from XSETTINGS (xsettingsd: `Xft/DPI`,
`Gdk/WindowScalingFactor`, `Gdk/UnscaledDPI`, as GNOME sets them) and from
`GDK_SCALE`, and as XSETTINGS change under an open window. zgx's must be
the scale Chrome 158 took in each (`X11_CASES`: Chrome multiplies GTK's
window scale by the font DPI over 96, in 64ths); Chrome's and GTK 4's are
reported beside it, a Chrome that differs noted. `--explore` adds cases
and asserts nothing.

    python3 scripts/fractional_scale_smoke.py target/debug/examples/fractional_scale --output out
"""
import argparse
import json
import os
import pathlib
import re
import select
import shutil
import subprocess
import tempfile
import time

from PIL import Image

from platform_smoke import stop
from sway_host import openbox_command, sway_config, wait_for_openbox

STEPS = (20, 27, 34, 41)
# Output name: (mode width, mode height, scale, logical x).
OUTPUTS = {"X11-1": (1000, 750, 1.25, 0), "X11-2": (1200, 900, 1.5, 800)}
LOGICAL = (800, 600)
CHROME_PAGE = """<!doctype html><html><head><meta charset="utf-8"><style>
html, body { margin: 0; background: #fff; }
div { position: absolute; background: #000; }
p { position: absolute; margin: 0; left: 20px; top: 130px; font: 16px sans-serif; color: #000; white-space: nowrap; }
</style></head><body>%s<p>Crisp text 0123 Hamburgefonstiv</p>
<script>
function title() { document.title = "chrome dpr=" + devicePixelRatio; }
title(); matchMedia("(resolution: " + devicePixelRatio + "dppx)").addEventListener("change", title);
setInterval(title, 250);
</script></body></html>"""


def chrome_page():
    blocks = []
    for i, at in enumerate(STEPS):
        thick = 1 if i < 2 else 2
        blocks.append(f'<div style="left:20px;top:{at}px;width:200px;height:{thick}px"></div>')
        blocks.append(f'<div style="left:{220 + at}px;top:20px;width:{thick}px;height:40px"></div>')
    blocks.append('<div style="left:20px;top:70px;width:100px;height:40px"></div>')
    return CHROME_PAGE % "".join(blocks)


def luma(pixel):
    r, g, b = pixel[:3]
    return (r * 299 + g * 587 + b * 114) // 1000


def crisp(picture, scale):
    """Each line's profile across it in `picture` (the output, the window
    fullscreen on it): the pixels that are neither white nor black (grey)
    and the black ones."""
    lines = []
    for i, at in enumerate(STEPS):
        thick = 1 if i < 2 else 2
        for axis in ("horizontal", "vertical"):
            # Across the line, from two logical pixels before it to two after.
            start = at if axis == "horizontal" else 220 + at
            span = range(int((start - 2) * scale), int((start + thick + 2) * scale) + 1)
            if axis == "horizontal":
                values = [luma(picture.getpixel((round(120 * scale), k))) for k in span]
            else:
                values = [luma(picture.getpixel((k, round(40 * scale)))) for k in span]
            grey = sum(1 for v in values if 24 < v < 232)
            black = sum(1 for v in values if v <= 24)
            lines.append({"axis": axis, "at": at, "thick": thick, "black": black, "grey": grey,
                          "profile": values})
    return lines


def protocol(text):
    """What a client's WAYLAND_DEBUG log says it asked and committed."""
    return {
        "preferred_scale": [int(v) for v in re.findall(r"wp_fractional_scale_v1#\d+\.preferred_scale\((\d+)\)", text)],
        "destination": [(int(w), int(h)) for w, h in re.findall(r"wp_viewport#\d+\.set_destination\((-?\d+), (-?\d+)\)", text)],
        "buffer_scale": [int(v) for v in re.findall(r"wl_surface#\d+\.set_buffer_scale\((\d+)\)", text)],
        "shm_buffers": sorted({(int(w), int(h)) for w, h in re.findall(
            r"wl_shm_pool#\d+\.create_buffer\(new id wl_buffer#\d+, \d+, (\d+), (\d+), \d+, \d+\)", text)}),
        "dmabuf_buffers": sorted({(int(w), int(h)) for w, h in re.findall(
            r"zwp_linux_buffer_params_v1#\d+\.create_immed\(new id wl_buffer#\d+, (\d+), (\d+),", text)}),
        "bound_fractional": "wp_fractional_scale_manager_v1#" in text and "get_fractional_scale" in text,
        "bound_viewporter": "get_viewport(" in text,
    }


def start_xvfb(output, env, size, name):
    with (output / f"xvfb-{name}.log").open("w") as log:
        xvfb = subprocess.Popen(["Xvfb", "-r", "-noreset", "-displayfd", "1", "-screen", "0", size, "-ac"],
                                stdout=subprocess.PIPE, stderr=log, text=True)
        if not select.select([xvfb.stdout], [], [], 30)[0]:
            raise RuntimeError("owned Xvfb startup timed out")
        env["DISPLAY"] = ":" + xvfb.stdout.readline().strip()
    return xvfb


def wayland(args, results):
    procs = []
    with tempfile.TemporaryDirectory(prefix="zgx-fractional-") as runtime:
        os.chmod(runtime, 0o700)
        config = pathlib.Path(runtime, "sway.conf")
        outputs = "".join(f"output {name} mode {w}x{h} position {x} 0 scale {s}\n"
                          for name, (w, h, s, x) in OUTPUTS.items())
        sway_config(config, "xwayland disable\nseat seat0 fallback true\ndefault_border none\n" + outputs
                    + 'for_window [title="^(zgx fractional probe|chrome dpr|gtk4 scale)"] fullscreen enable\n')
        (args.output / "sway.conf").write_text(config.read_text())
        env = dict(os.environ, XDG_RUNTIME_DIR=runtime, WLR_BACKENDS="x11", WLR_X11_OUTPUTS="2",
                   WLR_RENDERER="pixman")
        for name in ("DISPLAY", "WAYLAND_DISPLAY", "SWAYSOCK", "I3SOCK"):
            env.pop(name, None)
        try:
            procs.append(start_xvfb(args.output, env, "2600x1100x24", "wayland"))
            with (args.output / "openbox.log").open("w") as log:
                wm = subprocess.Popen(openbox_command(args.output), env=env, stdout=log, stderr=log)
            procs.append(wm)
            wait_for_openbox(env, args.output, wm)
            with (args.output / "sway.log").open("w") as log:
                compositor = subprocess.Popen(["sway", "--unsupported-gpu", "--config", str(config)],
                                              env=env, stdout=log, stderr=log)
            procs.append(compositor)
            deadline = time.monotonic() + 10
            while True:
                sockets = list(pathlib.Path(runtime).glob("sway-ipc*.sock"))
                displays = [p for p in pathlib.Path(runtime).glob("wayland-*") if p.suffix != ".lock"]
                if sockets and displays:
                    break
                if time.monotonic() > deadline or compositor.poll() is not None:
                    raise RuntimeError("owned compositor startup failed")
                time.sleep(.05)
            env.update(WAYLAND_DISPLAY=displays[0].name, SWAYSOCK=str(sockets[0]))

            def ipc(*parts):
                return json.loads(subprocess.check_output(["swaymsg", "-s", str(sockets[0]), *map(str, parts)],
                                                          env=env, text=True))

            deadline = time.monotonic() + 10
            while True:
                state = {o["name"]: o for o in ipc("-t", "get_outputs")}
                if all(name in state and state[name]["scale"] == s and state[name]["current_mode"]["width"] == w
                       for name, (w, h, s, x) in OUTPUTS.items()):
                    break
                if time.monotonic() > deadline:
                    raise RuntimeError(f"outputs not configured: {state}")
                time.sleep(.1)
            (args.output / "outputs.json").write_text(json.dumps(state, indent=1))
            page = pathlib.Path(runtime, "page.html")
            page.write_text(chrome_page())
            clients = {
                "zgx": ([str(args.binary.resolve()), "--smoke-test"], "^zgx fractional probe$",
                        {"WINIT_UNIX_BACKEND": "wayland", "ZGX_PROBE_SECONDS": "60"}),
                "chrome": ([args.chrome, "--ozone-platform=wayland", "--no-sandbox", "--disable-gpu",
                            "--disable-dev-shm-usage", "--no-first-run", "--no-default-browser-check", "--test-type",
                            "--password-store=basic", f"--user-data-dir={runtime}/chrome-profile",
                            f"--app=file://{page}"], "^chrome dpr=", {}),
                "gtk4": (["python3", str(pathlib.Path(__file__).with_name("fractional_gtk4.py")), "60"],
                         "^gtk4 scale=", {"GDK_BACKEND": "wayland"}),
            }
            for name, (command, title, extra) in clients.items():
                if name == "chrome" and not args.chrome:
                    results["wayland"][name] = {"skipped": "no Chrome"}
                    continue
                if name == "gtk4" and not has_gtk4():
                    results["wayland"][name] = {"skipped": "no GTK 4 introspection (gir1.2-gtk-4.0)"}
                    continue
                ipc("focus", "output", next(iter(OUTPUTS)))
                results["wayland"][name] = client_on_outputs(args, env, ipc, name, command, title, extra)
        finally:
            for process in reversed(procs):
                stop(process)


def has_gtk4():
    return subprocess.run(["python3", "-c", "import gi; gi.require_version('Gtk', '4.0')"],
                          capture_output=True).returncode == 0


def find(ipc, title):
    def walk(node):
        if node.get("name") and re.search(title, node["name"]) and node.get("type") == "con":
            yield node
        for child in node.get("nodes", []) + node.get("floating_nodes", []):
            yield from walk(child)
    found = list(walk(ipc("-t", "get_tree")))
    return found[0] if found else None


def output_of(ipc, con_id):
    for output in ipc("-t", "get_tree")["nodes"]:
        def has(node):
            return node.get("id") == con_id or any(has(c) for c in node.get("nodes", []) + node.get("floating_nodes", []))
        if has(output):
            return output["name"]
    return None


def client_on_outputs(args, env, ipc, name, command, title, extra):
    client_env = dict(env, WAYLAND_DEBUG="1", **extra)
    client_env.pop("DISPLAY", None)
    log_path = args.output / f"wayland-{name}.log"
    protocol_path = args.output / f"wayland-{name}-protocol.log"
    result = {}
    with log_path.open("w") as log, protocol_path.open("w") as wire:
        app = subprocess.Popen(command, env=client_env, stdout=log, stderr=wire)
        try:
            deadline = time.monotonic() + 30
            node = None
            while time.monotonic() < deadline and app.poll() is None:
                node = find(ipc, title)
                if node and node.get("fullscreen_mode"):
                    break
                time.sleep(.2)
            if not node:
                return {"error": f"no window titled {title}", "exit": app.poll()}
            for index, (output_name, (w, h, scale, _)) in enumerate(OUTPUTS.items()):
                # What the client says from here on is about this output.
                heard = len(protocol_path.read_text(errors="replace")) if index else 0
                if index:
                    ipc(f"[con_id={node['id']}]", "move", "container", "to", "output", output_name)
                    time.sleep(.3)
                    ipc(f"[con_id={node['id']}]", "fullscreen", "enable")
                # The frame for this output: its buffer committed, then a
                # moment for the compositor to show it.
                deadline = time.monotonic() + 15
                while time.monotonic() < deadline:
                    text = protocol_path.read_text(errors="replace")
                    info = protocol(text[heard:])
                    if output_of(ipc, node["id"]) == output_name and (
                            (w, h) in info["shm_buffers"] + info["dmabuf_buffers"]):
                        break
                    time.sleep(.2)
                time.sleep(1.5)
                shot = args.output / f"wayland-{name}-{output_name}.png"
                subprocess.run(["grim", "-o", output_name, str(shot)], env=env, check=True)
                picture = Image.open(shot).convert("RGB")
                text = protocol_path.read_text(errors="replace")
                lines = crisp(picture, scale)
                picture.crop((0, 0, round(440 * scale), round(160 * scale))).save(
                    args.output / f"wayland-{name}-{output_name}-crop.png")
                result[output_name] = {
                    "scale": scale,
                    "on_output": output_of(ipc, node["id"]),
                    "protocol_since_move": protocol(text[heard:]),
                    "title": (find(ipc, title) or {}).get("name"),
                    "lines_crisp": all(line["grey"] == 0 and line["black"] > 0 for line in lines),
                    "grey_pixels": sum(line["grey"] for line in lines),
                    "lines": [{k: v for k, v in line.items() if k != "profile"} for line in lines],
                    "profiles": [line["profile"] for line in lines],
                }
            result["protocol"] = protocol(protocol_path.read_text(errors="replace"))
            result["stdout"] = log_path.read_text(errors="replace")[-2000:]
        finally:
            stop(app)
    return result


# X11 cases: (name, environment, xrdb resources, XSETTINGS, XSETTINGS
# after a live change or None, the scale Chrome 158 takes or None where
# only reported). XSETTINGS integers: Xft/DPI and Gdk/UnscaledDPI are
# 1024ths of a DPI (120 is 122880).
GNOME_2 = "Gdk/WindowScalingFactor 2\nXft/DPI 196608\nGdk/UnscaledDPI 98304\n"
X11_CASES = [
    ("default", {}, None, None, None, 1.0),
    ("xrdb Xft.dpi 120", {}, "Xft.dpi: 120\n", None, None, 1.25),
    ("xsettings Xft/DPI 120", {}, None, "Xft/DPI 122880\n", None, 1.25),
    ("xrdb Xft.dpi 110", {}, "Xft.dpi: 110\n", None, None, 1.140625),
    ("GDK_SCALE=2", {"GDK_SCALE": "2"}, None, None, None, 2.0),
    ("GDK_SCALE=2 + xrdb Xft.dpi 120", {"GDK_SCALE": "2"}, "Xft.dpi: 120\n", None, None, 2.5),
    ("xsettings Gdk/WindowScalingFactor 2", {}, None, "Gdk/WindowScalingFactor 2\n", None, 2.0),
    # GNOME at 2: its Xft/DPI holds the 2, Gdk/UnscaledDPI does not.
    ("GNOME 2: scaling 2, Xft/DPI 192, UnscaledDPI 96", {}, None, GNOME_2, None, 2.0),
    ("GNOME 2, Large Text: scaling 2, Xft/DPI 240, UnscaledDPI 120", {}, None,
     "Gdk/WindowScalingFactor 2\nXft/DPI 245760\nGdk/UnscaledDPI 122880\n", None, 2.5),
    # GDK_SCALE scales Xft/DPI as it is, the 2 GNOME put in it included.
    ("GDK_SCALE=2 + GNOME 2", {"GDK_SCALE": "2"}, None, GNOME_2, None, 4.0),
    # Changed while the window is open (a scale changed in GNOME's Settings).
    ("live: Gdk/WindowScalingFactor 1 -> 2", {}, None, "Gdk/WindowScalingFactor 1\n",
     "Gdk/WindowScalingFactor 2\n", [1.0, 2.0]),
    ("live: Xft/DPI 96 -> 144", {}, None, "Xft/DPI 98304\n", "Xft/DPI 147456\n", [1.0, 1.5]),
]
X11_EXPLORE = [
    ("xsettings scaling 2 + Xft/DPI 192", {}, None, "Gdk/WindowScalingFactor 2\nXft/DPI 196608\n", None, None),
    ("UnscaledDPI 120 alone", {}, None, "Gdk/UnscaledDPI 122880\n", None, None),
    ("UnscaledDPI 120 + Xft/DPI 96", {}, None, "Xft/DPI 98304\nGdk/UnscaledDPI 122880\n", None, None),
    ("xsettings scaling 2 + xrdb Xft.dpi 192", {}, "Xft.dpi: 192\n", "Gdk/WindowScalingFactor 2\n", None, None),
    ("GDK_DPI_SCALE=1.25", {"GDK_DPI_SCALE": "1.25"}, None, None, None, None),
    ("xrdb Xft.dpi 72", {}, "Xft.dpi: 72\n", None, None, None),
    ("xrdb Xft.dpi 100", {}, "Xft.dpi: 100\n", None, None, None),
]


def zgx_scale(line):
    """The scale of zgx's display, else its physical width over logical."""
    sizes = re.findall(r"FRACTIONAL logical=([\d.]+)x([\d.]+) physical=(\d+)x(\d+) scale=([\d.?]+)", line)
    if not sizes:
        return None
    lw, _, pw, _, scale = sizes[-1]
    if scale != "?":
        return float(scale)
    return round(float(pw) / float(lw), 6) if float(lw) else None


def x11_client(args, env, name, app_env, page, runtime, change):
    """The scale `name` takes, then (with `change`, called once it has one)
    the scale it moves to."""
    if name == "zgx":
        command = [str(args.binary.resolve()), "--smoke-test"]
        client_env = dict(app_env, WINIT_UNIX_BACKEND="x11", ZGX_PROBE_SECONDS="20")
    elif name == "chrome":
        command = [args.chrome, "--ozone-platform=x11", "--no-sandbox", "--disable-gpu",
                   "--disable-dev-shm-usage", "--no-first-run", "--no-default-browser-check", "--test-type",
                   "--password-store=basic", f"--user-data-dir={runtime}/chrome-profile", f"--app=file://{page}"]
        client_env = dict(app_env, GDK_BACKEND="x11")
    else:
        command = ["python3", str(pathlib.Path(__file__).with_name("fractional_gtk4.py")), "30"]
        client_env = dict(app_env, GDK_BACKEND="x11")
    title = {"chrome": r"chrome dpr=([\d.]+)", "gtk4": r"gtk4 scale=([\d.]+)"}.get(name)
    out = subprocess.PIPE if name == "zgx" else subprocess.DEVNULL
    with (args.output / f"x11-{name}.log").open("a") as log:
        client = subprocess.Popen(command, env=client_env, stdout=out, stderr=log, text=True)
        seen = []
        buffer = ""

        def latest():
            nonlocal buffer
            if name == "zgx":
                while select.select([client.stdout], [], [], 0)[0]:
                    chunk = os.read(client.stdout.fileno(), 65536).decode(errors="replace")
                    if not chunk:
                        break
                    buffer += chunk
                    log.write(chunk)
                return zgx_scale(buffer)
            value = None
            names = subprocess.run(["xdotool", "search", "--name", title.split("(")[0]],
                                   env=env, capture_output=True, text=True).stdout.split()
            for window in names:
                got = subprocess.run(["xdotool", "getwindowname", window], env=env,
                                     capture_output=True, text=True).stdout
                match = re.search(title, got)
                if match:
                    value = float(match.group(1))
            return value

        try:
            for phase in ("first", "changed") if change else ("first",):
                if phase == "changed":
                    change()
                deadline = time.monotonic() + 20
                while time.monotonic() < deadline and client.poll() is None:
                    value = latest()
                    if value is not None and (phase == "first" or value != seen[0]):
                        # A moment more for a later value (a window resized
                        # twice), then the last.
                        time.sleep(1)
                        value = latest()
                        break
                    time.sleep(.3)
                else:
                    value = latest() if client.poll() is None else None
                seen.append(value)
        finally:
            stop(client)
    return seen


def x11(args, results):
    cases = X11_CASES + (X11_EXPLORE if args.explore else [])
    for case, extra, resources, xsettings, live, _ in cases:
        procs = []
        env = dict(os.environ)
        for name in ("DISPLAY", "WAYLAND_DISPLAY", "SWAYSOCK", "I3SOCK", "GDK_SCALE", "GDK_DPI_SCALE"):
            env.pop(name, None)
        row = {}
        with tempfile.TemporaryDirectory(prefix="zgx-fractional-x11-") as runtime:
            os.chmod(runtime, 0o700)
            env["XDG_RUNTIME_DIR"] = runtime
            try:
                procs.append(start_xvfb(args.output, env, "1600x1000x24", "x11"))
                with (args.output / "openbox-x11.log").open("a") as log:
                    wm = subprocess.Popen(openbox_command(args.output), env=env, stdout=log, stderr=log)
                procs.append(wm)
                wait_for_openbox(env, args.output, wm)
                if resources:
                    subprocess.run(["xrdb", "-merge"], input=resources, env=env, text=True, check=True)
                conf = pathlib.Path(runtime, "xsettingsd.conf")
                settings = None
                if xsettings:
                    conf.write_text(xsettings)
                    settings = subprocess.Popen(["xsettingsd", "-c", str(conf)], env=env,
                                                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                    procs.append(settings)
                    time.sleep(.5)
                page = pathlib.Path(runtime, "page.html")
                page.write_text(chrome_page())
                app_env = dict(env, **extra)

                def change():
                    # xsettingsd rereads its file on SIGHUP and sets the
                    # new settings on the screen, as a desktop's change.
                    conf.write_text(live)
                    settings.send_signal(1)

                for name in ("zgx", "chrome", "gtk4"):
                    if name == "chrome" and not args.chrome:
                        continue
                    if name == "gtk4" and not has_gtk4():
                        continue
                    if xsettings:
                        conf.write_text(xsettings)
                        settings.send_signal(1)
                        time.sleep(.3)
                    with (args.output / f"x11-{name}.log").open("a") as log:
                        log.write(f"== {case}\n")
                    seen = x11_client(args, env, name, app_env, page, runtime, change if live else None)
                    row[name] = seen if live else seen[0]
            finally:
                for process in reversed(procs):
                    stop(process)
        results["x11"][case] = row
        print(f"X11 {case}: {row}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=pathlib.Path)
    parser.add_argument("--output", type=pathlib.Path, required=True)
    parser.add_argument("--chrome", default=shutil.which("google-chrome") or shutil.which("chrome"))
    parser.add_argument("--explore", action="store_true", help="report only, assert nothing, more X11 cases")
    parser.add_argument("--only", choices=("wayland", "x11"))
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    results = {"wayland": {}, "x11": {}}
    try:
        if args.only != "x11":
            wayland(args, results)
        if args.only != "wayland":
            x11(args, results)
    finally:
        (args.output / "results.json").write_text(json.dumps(results, indent=1))
    for name, result in results["wayland"].items():
        for output_name in OUTPUTS:
            if output_name in result:
                r = result[output_name]
                print(f"WAYLAND {name} {output_name}: crisp={r['lines_crisp']} grey={r['grey_pixels']} "
                      f"buffers={r['protocol_since_move']['shm_buffers'] + r['protocol_since_move']['dmabuf_buffers']} "
                      f"preferred={r['protocol_since_move']['preferred_scale']} "
                      f"destination={r['protocol_since_move']['destination'][-1:]} title={r['title']}", flush=True)
        if "error" in result or "skipped" in result:
            print(f"WAYLAND {name}: {result}", flush=True)
    if args.explore:
        return
    zgx = results["wayland"].get("zgx", {})
    for output_name, (w, h, scale, _) in OUTPUTS.items() if args.only != "x11" else ():
        r = zgx[output_name]
        info = r["protocol_since_move"]
        assert r["on_output"] == output_name, (output_name, r["on_output"])
        assert round(scale * 120) in info["preferred_scale"], (output_name, info["preferred_scale"])
        # Its viewport's destination: set again after a move only if it
        # changed (the window is 800 by 600 on both).
        destination = info["destination"] or zgx["protocol"]["destination"]
        assert destination and destination[-1] == LOGICAL, (output_name, info["destination"])
        assert (w, h) in info["shm_buffers"] + info["dmabuf_buffers"], (output_name, info)
        assert all(s == 1 for s in zgx["protocol"]["buffer_scale"]), zgx["protocol"]["buffer_scale"]
        assert r["lines_crisp"], (output_name, r["lines"])
    if args.only != "x11":
        print("PASS: zgx draws at 1.25 and 1.5 itself (wp_fractional_scale_v1 + wp_viewporter), "
              "its lines crisp on both outputs")
    if args.only == "wayland":
        return
    for case, _, _, _, _, expected in X11_CASES:
        row = results["x11"][case]
        assert row["zgx"] == expected, (case, row)
        if args.chrome and row.get("chrome") != expected:
            print(f"NOTE: Chrome takes {row.get('chrome')} under {case}, not {expected}", flush=True)
    print("PASS: on X11 zgx takes Chrome's scale from Xft.dpi, XSETTINGS and GTK's window scale")


if __name__ == "__main__":
    main()
