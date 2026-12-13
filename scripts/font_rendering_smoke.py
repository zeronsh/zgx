#!/usr/bin/env python3
"""Text drawn as fontconfig and the desktop say, as Chrome on Linux draws it.

Each case runs the `font_rendering` example under Xvfb, Openbox and
xsettingsd (GTK's `Xft/*` settings) with a fontconfig file of its own: the
system's, or the font directories alone plus rules. It checks:

- zgx's reading of DejaVu Sans at 15px (`RENDERING`) is fontconfig's
  (`fc-match -v`), with the desktop's antialiasing and subpixel order where
  fontconfig sets none, as Chrome takes them (`gfx::GetFontRenderParams`);
- the window's pixels: two grey levels with antialiasing off (black and
  white), more with it on; one image for every `i` of a run where Chrome
  puts glyphs on whole pixels (antialiasing off, or medium or full hinting
  at 1x), several where it places them by fractions (none or slight
  hinting, or above 1x).

    python3 scripts/font_rendering_smoke.py target/debug/examples/font_rendering --output out
"""
import argparse
import hashlib
import json
import os
import pathlib
import select
import subprocess
import sys
import time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from platform_smoke import private_runtime, stop, wait_for_wm  # noqa: E402

# A name, XSETTINGS (`Xft/*`), the fontconfig base and its rules, the scale.
CASES = [
    ("system", {}),
    ("bare", {"fc_base": "bare"}),
    ("desktop antialiasing off", {"fc_base": "bare", "aa": 0}),
    ("desktop order bgr", {"fc_base": "bare", "rgba": "bgr"}),
    ("desktop order vrgb", {"fc_base": "bare", "rgba": "vrgb"}),
    ("desktop hint style ignored", {"fc_base": "bare", "hintstyle": "hintnone"}),
    ("fontconfig over desktop order", {"fc_base": "bare", "fc": [("rgba", "const", "bgr")]}),
    ("fontconfig antialiasing off", {"fc_base": "bare", "fc": [("antialias", "bool", "false")]}),
    ("fontconfig slight", {"fc_base": "bare", "fc": [("hintstyle", "const", "hintslight")]}),
    ("fontconfig medium", {"fc_base": "bare", "fc": [("hintstyle", "const", "hintmedium")]}),
    ("fontconfig none", {"fc_base": "bare", "fc": [("hintstyle", "const", "hintnone")]}),
    ("fontconfig hinting off", {"fc_base": "bare", "fc": [("hinting", "bool", "false")]}),
    ("full at 2x", {"fc_base": "bare", "scale": 2}),
    ("antialiasing off at 2x", {"fc_base": "bare", "aa": 0, "scale": 2}),
]
HINTING = ["None", "Slight", "Medium", "Full"]
# fontconfig's `rgba` constants: unknown, rgb, bgr, vrgb, vbgr, none.
ORDERS = ["None", "Rgb", "Bgr", "Vrgb", "Vbgr", "None"]
XS_ORDERS = {"none": "None", "rgb": "Rgb", "bgr": "Bgr", "vrgb": "Vrgb", "vbgr": "Vbgr"}


def xsettings(c):
    return "\n".join([f"Xft/Antialias {c.get('aa', 1)}", "Xft/Hinting 1",
                      f'Xft/HintStyle "{c.get("hintstyle", "hintslight")}"',
                      f'Xft/RGBA "{c.get("rgba", "rgb")}"', f"Xft/DPI {96 * 1024}"]) + "\n"


def fonts_conf(c, private):
    parts = ['<?xml version="1.0"?><!DOCTYPE fontconfig SYSTEM "fonts.dtd"><fontconfig>']
    if c.get("fc_base", "system") == "system":
        parts.append("<include>/etc/fonts/fonts.conf</include>")
    else:
        parts.append(f"<dir>/usr/share/fonts</dir><cachedir>{private}/fc-cache</cachedir>")
    for name, kind, value in c.get("fc", []):
        parts.append(f'<match target="pattern"><edit name="{name}" mode="assign">'
                     f'<{kind}>{value}</{kind}></edit></match>')
    parts.append("</fontconfig>")
    return "".join(parts)


def fc_match(env):
    """fontconfig's values for the face, as `fc-match -v` prints them."""
    out = subprocess.run(["fc-match", "-v", "DejaVu Sans:pixelsize=15"], env=env, capture_output=True,
                         text=True, check=True).stdout
    found = {}
    for line in out.splitlines():
        key, _, value = line.strip().partition(":")
        if key in ("antialias", "hinting", "hintstyle", "rgba"):
            found[key] = value.strip().split("(")[0]
    return found


def expected(fc, c):
    """How Chrome reads the face: fontconfig's values, the desktop's
    antialiasing and order where fontconfig has none (its hint style
    never: fontconfig's defaults always set one)."""
    antialias = fc["antialias"] == "True" if "antialias" in fc else bool(c.get("aa", 1))
    if fc.get("hinting", "True") == "False":
        hinting = "None"
    else:
        hinting = HINTING[int(fc.get("hintstyle", 3))]
    if "rgba" in fc and int(fc["rgba"]) != 0:
        subpixel = ORDERS[int(fc["rgba"])]
    else:
        subpixel = XS_ORDERS[c.get("rgba", "rgb")]
    if not antialias:
        hinting, subpixel = "Full", "None"
    return {"antialias": antialias, "hinting": hinting, "subpixel": subpixel}


def analyse(path, scale):
    """The text's grey levels and how many images its run of i's takes."""
    from PIL import Image
    img = Image.open(path).convert("RGB")
    w, h = img.size
    px = img.load()
    reds = [y for y in range(h // 2) if px[2, y][0] > 200 and px[2, y][1] < 80]
    if not reds:
        return {"error": "no marker"}
    origin = max(reds) + 1 - int(16 * scale)
    top, bottom = origin + int(20 * scale), min(origin + int(50 * scale), h)
    ink = [(x, y, *px[x, y]) for y in range(top, bottom) for x in range(int(12 * scale), w)
           if px[x, y] != (255, 255, 255)]
    if not ink:
        return {"error": "no ink"}
    levels = {(r + g + b) // 3 for *_, r, g, b in ink}
    blobs, current = [], []
    for x in sorted({x for x, *_ in ink}):
        if current and x != current[-1] + 1:
            blobs.append(current)
            current = []
        current.append(x)
    blobs.append(current)
    shapes = {hashlib.md5(bytes(v for x in blob for y in range(top, bottom) for v in px[x, y])).hexdigest()
              for blob in blobs[-30:]}
    return {"levels": len(levels), "i_shapes": len(shapes), "blobs": len(blobs)}


def run(args, name, c):
    slug = name.replace(" ", "-")
    scale = c.get("scale", 1)
    with private_runtime("zgx-fonts-") as private:
        env = dict(os.environ, XDG_RUNTIME_DIR=private, HOME=private, WINIT_X11_SCALE_FACTOR=str(scale),
                   ZGX_PROBE_SECONDS="20")
        for key in ("WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS", "GDK_SCALE"):
            env.pop(key, None)
        conf = pathlib.Path(private, "fonts.conf")
        conf.write_text(fonts_conf(c, private))
        env["FONTCONFIG_FILE"] = str(conf)
        procs = []

        def launch(label, command, **options):
            log = (args.output / f"{slug}-{label}.log").open("w")
            child = subprocess.Popen(command, env=options.pop("env", env), stdout=options.pop("stdout", log),
                                     stderr=log, **options)
            procs.append(child)
            return child
        try:
            xvfb = launch("xvfb", ["Xvfb", "-r", "-noreset", "-displayfd", "1", "-screen", "0", "1600x1000x24",
                                   "-ac"], stdout=subprocess.PIPE, text=True)
            select.select([xvfb.stdout], [], [], 30)
            env["DISPLAY"] = ":" + xvfb.stdout.readline().strip()
            launch("openbox", ["openbox"])
            wait_for_wm(env)
            xs = pathlib.Path(private, "xsettingsd.conf")
            xs.write_text(xsettings(c))
            launch("xsettingsd", ["xsettingsd", "-c", str(xs)])
            time.sleep(.5)
            fc = fc_match(env)
            app = launch("app", [str(args.binary)], stdout=subprocess.PIPE, text=True)
            reading, deadline = None, time.monotonic() + 30
            while reading is None and time.monotonic() < deadline:
                ready, _, _ = select.select([app.stdout], [], [], 1)
                if ready:
                    line = app.stdout.readline()
                    if not line:
                        break
                    if line.startswith("RENDERING "):
                        reading = json.loads(line[len("RENDERING "):])
            window = None
            while not window and time.monotonic() < deadline:
                found = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", "zgx font rendering"],
                                       env=env, capture_output=True, text=True).stdout.split()
                window = found[0] if found else None
                if not window:
                    time.sleep(.2)
            if not window:
                return {"error": "no window", "reading": reading}
            time.sleep(1.5)
            shot = args.output / f"{slug}.png"
            subprocess.run(["import", "-window", window, str(shot)], env=env, check=True)
            return {"fontconfig": fc, "expected": expected(fc, c), "reading": reading,
                    "pixels": analyse(shot, scale)}
        finally:
            for child in reversed(procs):
                stop(child)


def check(name, c, result):
    """What's wrong with a case's result, as lines."""
    if "error" in result:
        return [f"{name}: {result['error']}"]
    failures = []
    want, reading, pixels = result["expected"], result["reading"], result["pixels"]
    if reading != want:
        failures.append(f"{name}: read {reading}, fontconfig and the desktop give {want}")
    if "error" in pixels:
        return failures + [f"{name}: {pixels['error']}"]
    if want["antialias"] != (pixels["levels"] > 2):
        failures.append(f"{name}: {pixels['levels']} grey levels with antialiasing {want['antialias']}")
    whole = not want["antialias"] or (want["hinting"] in ("Medium", "Full") and c.get("scale", 1) == 1)
    if whole != (pixels["i_shapes"] == 1):
        failures.append(f"{name}: {pixels['i_shapes']} images of i, whole pixels expected: {whole}")
    return failures


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary", type=pathlib.Path)
    parser.add_argument("--output", type=pathlib.Path, required=True)
    parser.add_argument("--only")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    results, failures = {}, []
    for name, c in CASES:
        if args.only and args.only not in name:
            continue
        results[name] = run(args, name, c)
        print(name, json.dumps(results[name]), flush=True)
        failures += check(name, c, results[name])
    (args.output / "results.json").write_text(json.dumps(results, indent=1))
    for failure in failures:
        print("FAIL", failure)
    if failures:
        sys.exit(1)
    print("font rendering: all checks passed")


if __name__ == "__main__":
    main()
