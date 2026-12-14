#!/usr/bin/env python3
"""Chrome parity: zgx's GPU renderer against headless Chrome on this machine.

Renders every scene of `crates/zgx-gpu/examples/chrome_parity.rs` with zgx
(offscreen, on the real GPU) and with Chrome's headless shell, twice: GPU
raster (the reference, as Chrome draws on screen with a GPU; on Linux on
SwiftShader, so a machine without one draws it too) and software raster. Prints
two tables per scale, by scene and by category: zgx against Chrome, and
Chrome's software raster against its GPU raster (the noise floor: a
difference below it is Chrome's own). Then a third, of geometry: how far
zgx's layout puts element boxes (each edge), text baselines and each
character's left edge from where Chrome's does, in device pixels: the
largest, the mean and how many are more than half a pixel off. Everything
goes to report.txt and report.json too.

    cargo build -p zgx-gpu --example chrome_parity
    python3 scripts/parity/run.py --chrome <chrome-headless-shell> [--out DIR]
        [--only flex_chips,shadows,text_*]

`--only` runs the scenes named, those of the categories named, and those
whose names start with a name ending in `*`.

`--dom DIR` also mounts each scene's zgx views as browser DOM with zgx-dom
(`crates/zgx-dom/bench/build.sh parity DIR` builds them into DIR), shows
them in the same Chrome, and prints two more tables per scale: zgx-dom
against Chrome's own HTML, and zgx-dom against zgx's GPU drawing. An app
is to look the same on the web as natively.

`--chrome-itself` takes Chrome itself (Chrome for Testing's `chrome`, run
headless) for the shell: it has the browser's settings the shell lacks (on
Windows, its fonts for each script), and is three to four times slower. The
Windows workflow's reference is Chrome itself.

Compare each OS's zgx with Chrome on the same OS. On Linux, Chrome hints
fonts as fontconfig says (`fc-match -v sans-serif`), as a desktop Chrome
does: the headless shell's own default, full hinting, puts every glyph on a
whole pixel, where Chrome on a desktop hinting slightly places them at
fractions. See docs/validation.md.

On macOS, Chrome draws each page with desktop Chrome's generic families
(sans-serif Helvetica, serif Times, and its per-script ones), set over the
DevTools protocol (`cdp.py`): the headless shell's own are Arial and Times
New Roman, and no flag or preference changes them.
"""
import argparse
import functools
import html
import http.server
import json
import os
import pathlib
import re
import platform
import shutil
import subprocess
import sys
import tempfile
import threading

import cdp

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
# GPU raster, as Chrome draws on screen with a usable GPU: ANGLE on Metal on
# macOS, on Direct3D 11 on Windows; on Linux ANGLE on SwiftShader, the same
# Ganesh raster on the CPU, so every machine (CI has no GPU) draws the same
# pictures: on a real GPU (ANGLE on GL or Vulkan) Chrome's edges are within
# 4 levels of it. Asked for ANGLE on GL without a GPU, the headless shell
# drew in software raster without a word (`check_gpu_raster`).
GPU_FLAGS = {
    "Darwin": ["--use-angle=metal", "--enable-gpu-rasterization"],
    "Linux": [
        "--use-angle=swiftshader",
        "--enable-unsafe-swiftshader",
        "--enable-gpu-rasterization",
        "--ignore-gpu-blocklist",
    ],
    "Windows": ["--use-angle=d3d11", "--enable-gpu-rasterization", "--ignore-gpu-blocklist"],
}
SOFTWARE_FLAGS = ["--disable-gpu"]
# A circle and a bordered rounded box: GPU raster covers their edges by
# distance, software raster by Skia's polygons, so the two pictures differ.
PROBE = (
    '<body style="margin:0;background:#fff">'
    '<div style="position:absolute;left:10px;top:10px;width:48px;height:48px;'
    'border-radius:24px;background:#000"></div>'
    '<div style="position:absolute;left:70px;top:10px;width:60px;height:40px;'
    'border-radius:12px;border:3px solid #036;background:#9cf"></div>'
)
# Ubuntu's AppArmor leaves an unpacked Chrome no sandbox; it loads only the
# pages this writes.
# Greyscale text: Chrome antialiases text in LCD subpixels where fontconfig
# says the screen's subpixel order (rgba), and zgx has no such mode; its
# weight and contrast are compared with Chrome's greyscale.
# Windows too: ClearType is Chrome's default there, and zgx has no subpixel mode.
COMMON_FLAGS = {"Linux": ["--no-sandbox", "--disable-lcd-text"], "Windows": ["--disable-lcd-text"]}
# fontconfig's hint styles, as Chrome's --font-render-hinting names them.
HINT_STYLES = {"0": "none", "1": "slight", "2": "medium", "3": "full"}


def linux_hinting():
    """The hinting fontconfig gives sans-serif here, as a desktop Chrome takes it.

    The headless shell hints fonts a page loads fully unless told, and Blink
    positions glyphs on whole pixels only where hinting is full
    (`WebFontRenderStyle::ApplyToSkFont`): on a desktop hinting slightly
    (fontconfig's default), Chrome places them at fractions of a pixel.
    """
    try:
        pattern = subprocess.run(
            ["fc-match", "-v", "sans-serif"], capture_output=True, text=True, check=True
        ).stdout
    except (OSError, subprocess.CalledProcessError):
        return None
    if re.search(r"^\s*hinting: False", pattern, re.M):
        return "none"
    style = re.search(r"^\s*hintstyle: (\d)", pattern, re.M)
    return HINT_STYLES.get(style.group(1)) if style else None
FAR = 0.5


# `Page.setFontFamilies`' parameters on macOS (`cdp.mac_font_families`),
# found once a run; elsewhere none, and Chrome is driven by its command line.
FAMILIES = None
# Chrome itself rather than its headless shell (`--chrome-itself`): every
# page over the DevTools protocol, its size and scale set there.
ITSELF = False
# What Chrome itself runs with besides the shell's flags: headless, and no
# first-run dialogs.
ITSELF_FLAGS = ["--headless=new", "--no-first-run", "--no-default-browser-check"]
# The features Chrome for Testing turns on that change what the shell draws
# here. Chrome itself runs with Chromium's field trial testing config
# (chrome://version: "Variations Source field-trial-config"), the shell
# without it. With these, the shell's pictures are Chrome itself's byte for
# byte in every scene: Graphite drawing small paths from its atlas and
# larger ones (from 32 device pixels) with MSAA (SVG edges), and images
# decoded ahead at the size they're drawn (a downscaled image's filtering).
# A feature's parameter goes inline: the shell ignores
# --force-fieldtrial-params.
# ZGX_PARITY_SHELL_FEATURES, comma separated, replaces this platform's list
# (empty: none), to find them again for a new Chrome.
SHELL_FEATURES = {
    "Darwin": [
        "SkiaGraphiteDrawListLayer",
        "SkiaGraphiteSmallPathAtlas:min_path_size_for_msaa/32",
        "SpeculativeImageDecodes",
    ],
    "Linux": ["SpeculativeImageDecodes"],
}


def screenshot(chrome, flags, page, shot, width, height, scale, profile):
    if FAMILIES or ITSELF:
        shown = cdp.Page(
            chrome, [f"--user-data-dir={profile}", *COMMON_FLAGS.get(platform.system(), []), *flags],
            width, height, scale, viewport=ITSELF,
        )
        try:
            shown.show(pathlib.Path(page).as_uri(), FAMILIES)
            with open(shot, "wb") as f:
                f.write(shown.screenshot())
        finally:
            shown.close()
        return
    subprocess.run(
        [
            chrome,
            f"--screenshot={shot}",
            f"--window-size={int(float(width))},{int(float(height))}",
            f"--force-device-scale-factor={scale}",
            "--virtual-time-budget=2000",
            f"--user-data-dir={profile}",
            *COMMON_FLAGS.get(platform.system(), []),
            *flags,
            pathlib.Path(page).as_uri(),
        ],
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )


def check_gpu_raster(chrome, out, profile):
    """Fail unless GPU_FLAGS draw in GPU raster here: a headless shell that
    can't have the GPU it was asked for falls back to software raster without
    a word, and every table would compare against the wrong Chrome."""
    page = os.path.join(out, "gpu-raster-probe.html")
    with open(page, "w") as f:
        f.write(PROBE)
    shots = []
    for tag, flags in (("gpu", GPU_FLAGS.get(platform.system(), [])), ("software", SOFTWARE_FLAGS)):
        shot = os.path.join(out, f"gpu-raster-probe.{tag}.png")
        screenshot(chrome, flags, page, shot, 140, 70, 1, profile)
        with open(shot, "rb") as f:
            shots.append(f.read())
    if shots[0] == shots[1]:
        raise SystemExit("Chrome drew GPU_FLAGS' picture in software raster: no GPU raster here")
    return f"{sum(a != b for a, b in zip(*shots)) + abs(len(shots[0]) - len(shots[1]))} bytes"


def chrome_geometry(chrome, flags, page, width, height, scale):
    """Where Chrome lays out the page's elements with ids (see GEOMETRY in the example)."""
    if FAMILIES or ITSELF:
        shown = cdp.Page(chrome, flags, width, height, scale, viewport=ITSELF)
        try:
            shown.show(pathlib.Path(page).as_uri() + "#geometry", FAMILIES)
            # Read once the budget is spent, as --dump-dom reads it.
            found = shown.evaluate("document.getElementById('geometry')?.textContent")
        finally:
            shown.close()
        if found is None:
            raise SystemExit(f"{page}: Chrome wrote no geometry")
        return json.loads(found)
    dom = subprocess.run(
        [
            chrome,
            "--dump-dom",
            f"--window-size={int(float(width))},{int(float(height))}",
            f"--force-device-scale-factor={scale}",
            "--virtual-time-budget=2000",
            *flags,
            pathlib.Path(page).as_uri() + "#geometry",
        ],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    found = re.search(r'<pre id="geometry">(.*?)</pre>', dom, re.S)
    if not found:
        raise SystemExit(f"{page}: Chrome wrote no geometry")
    return json.loads(html.unescape(found.group(1)))


def offsets(zgx, chrome):
    """How far each measure of zgx's is from Chrome's: boxes (four edges),
    baselines (line by line) and glyphs (by character)."""
    found = {"boxes": [], "baselines": [], "glyphs": []}
    for id, a in zgx.items():
        b = chrome.get(id)
        if b is None:
            raise SystemExit(f"Chrome has no element {id}")
        if "box" in a and "box" in b:
            (ax, ay, aw, ah), (bx, by, bw, bh) = a["box"], b["box"]
            found["boxes"] += [ax - bx, ay - by, ax + aw - bx - bw, ay + ah - by - bh]
        found["baselines"] += [p - q for p, q in zip(a.get("lines", []), b.get("lines", []))]
        # A line missing on either side counts as off by its height, far.
        found["baselines"] += [float("inf")] * abs(len(a.get("lines", [])) - len(b.get("lines", [])))
        glyphs = b.get("glyphs", {})
        found["glyphs"] += [x - glyphs[i] for i, x in a.get("glyphs", {}).items() if i in glyphs]
    return found


def stats(values):
    off = [abs(v) for v in values]
    if not off:
        return None
    return {
        "max": max(off),
        "mean": sum(off) / len(off),
        "far": sum(1 for v in off if v > FAR),
        "count": len(off),
    }


def geometry_table(rows):
    """rows: (scene, category, offsets); a table by scene, then by category and all."""
    kinds = ("boxes", "baselines", "glyphs")
    cell = lambda s: "{:>6} {:>6} {:>7}".format("-", "-", "-") if s is None else "{:6.2f} {:6.2f} {:>7}".format(
        min(s["max"], 999.99), min(s["mean"], 999.99), f"{s['far']}/{s['count']}"
    )
    head = "{:<22} {:<10} ".format("scene", "category") + "  ".join(
        "{:>6} {:>6} {:>7}".format(label, "mean", f">{FAR}") for label in ("boxes", "lines", "glyphs")
    )
    lines = [head]
    data = {"scenes": {}, "categories": {}}
    totals = {}
    for name, category, found in rows:
        row = {k: stats(found[k]) for k in kinds}
        data["scenes"][name] = row
        lines.append("{:<22} {:<10} ".format(name, category) + "  ".join(cell(row[k]) for k in kinds))
        for group in (category, "all"):
            for k in kinds:
                totals.setdefault(group, {k: [] for k in kinds})[k] += found[k]
    lines.append("")
    for group in sorted(totals, key=lambda g: (g == "all", g)):
        row = {k: stats(totals[group][k]) for k in kinds}
        data["categories"][group] = row
        lines.append("{:<22} {:<10} ".format("", group) + "  ".join(cell(row[k]) for k in kinds))
    return "\n".join(lines) + "\n", data


def pixel_json(table):
    """The diff table, as {scenes, categories}: mean, far (%), edges."""
    data = {"scenes": {}, "categories": {}}
    for line in table.splitlines()[1:]:
        f = line.split()
        if len(f) == 5:
            data["scenes"][f[0]] = {"category": f[1], "mean": float(f[2]), "far": float(f[3].rstrip("%")), "edges": float(f[4])}
        elif len(f) == 4:
            data["categories"][f[0]] = {"mean": float(f[1]), "far": float(f[2].rstrip("%")), "edges": float(f[3])}
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--chrome", required=True, help="chrome-headless-shell, or Chrome itself with --chrome-itself")
    parser.add_argument(
        "--chrome-itself",
        action="store_true",
        help="--chrome is Chrome itself (headless), with the browser's font settings the shell lacks",
    )
    parser.add_argument(
        "--bin",
        default=os.path.join(
            os.environ.get("CARGO_TARGET_DIR", os.path.join(ROOT, "target")),
            "debug",
            "examples",
            "chrome_parity" + (".exe" if platform.system() == "Windows" else ""),
        ),
    )
    parser.add_argument("--out", default=None, help="where the pictures go")
    parser.add_argument("--scales", default="1,2")
    parser.add_argument("--dom", default=None, help="zgx-dom's parity build (bench/build.sh parity DIR)")
    parser.add_argument(
        "--only",
        default="",
        help="scenes to run, by name or category, comma separated; a name ending in * is a prefix",
    )
    parser.add_argument(
        "--raster",
        choices=("gpu", "cpu"),
        default="gpu",
        help="Chrome's raster to compare with: GPU (as on screen, checked) or software",
    )
    parser.add_argument(
        "--skip-noise",
        action="store_true",
        help="no software raster pass (the noise floor): guard.py's check, whose baseline has it",
    )
    args = parser.parse_args()
    global FAMILIES, ITSELF
    ITSELF = args.chrome_itself
    if ITSELF:
        if args.dom:
            raise SystemExit("--dom takes the headless shell")
        COMMON_FLAGS.setdefault(platform.system(), []).extend(ITSELF_FLAGS)
    else:
        features = os.environ.get("ZGX_PARITY_SHELL_FEATURES")
        features = features.split(",") if features is not None else SHELL_FEATURES.get(platform.system(), [])
        if features := [f for f in features if f]:
            COMMON_FLAGS.setdefault(platform.system(), []).append(f"--enable-features={','.join(features)}")
        if platform.system() == "Darwin":
            # Chrome itself has them already.
            FAMILIES = cdp.mac_font_families()
    out = os.path.abspath(args.out or tempfile.mkdtemp(prefix="chrome-parity-"))
    gpu = GPU_FLAGS.get(platform.system(), []) if args.raster == "gpu" else SOFTWARE_FLAGS
    profile = tempfile.mkdtemp(prefix="chrome-parity-profile-")
    report = []
    if platform.system() == "Linux" and (hinting := linux_hinting()):
        COMMON_FLAGS["Linux"].append(f"--font-render-hinting={hinting}")
        report.append(f"Chrome hints as fontconfig does here: {hinting}")
    os.makedirs(out, exist_ok=True)
    if args.raster == "gpu":
        report.append(f"Chrome raster: gpu (its probe differs from software raster's by {check_gpu_raster(args.chrome, out, profile)})")
    else:
        report.append("Chrome raster: cpu (software)")
    if FAMILIES:
        report.append(f"Chrome's generic families, desktop Chrome's: {FAMILIES['fontFamilies']}")
    results = {}
    served = None
    if args.dom:
        # Module scripts and wasm load over HTTP, not file://.
        shutil.copytree(args.dom, os.path.join(out, "dom"), dirs_exist_ok=True)
        class Quiet(http.server.SimpleHTTPRequestHandler):
            def log_message(self, *_):
                pass

        handler = functools.partial(Quiet, directory=out)
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        served = f"http://127.0.0.1:{server.server_address[1]}"
    for scale in args.scales.split(","):
        results[scale] = {}
        drawn = subprocess.run(
            [args.bin, "render", out, scale],
            check=True,
            capture_output=True,
            text=True,
            env={**os.environ, "ZGX_PARITY_ONLY": args.only},
        )
        if len(results) == 1:
            report += [line for line in drawn.stderr.splitlines() if line.startswith("zgx on")] + [""]
        with open(os.path.join(out, "scenes.tsv")) as f:
            scenes = [line.rstrip("\n").split("\t") for line in f if line.strip()]
        for name, _category, width, height in scenes:
            rasters = (("chrome", gpu),) + (() if args.skip_noise else (("chrome-sw", SOFTWARE_FLAGS),))
            for tag, flags in rasters:
                shot = os.path.join(out, f"{name}@{scale}x.{tag}.png")
                page = os.path.join(out, f"{name}.html")
                screenshot(args.chrome, flags, page, shot, width, height, scale, profile)
        for name, _category, width, height in scenes if served else []:
            with open(os.path.join(out, f"{name}.html")) as f:
                page = f.read()
            # The scene's own script (its after-mount step) once it is mounted.
            body = re.search(r"<body>(.*)</body>", page, re.S).group(1)
            after = "".join(re.findall(r"<script>(.*?)</script>", body, re.S))
            mount = (
                '<script type="module">import init, { mount_scene } from "./dom/parity.js";'
                f' await init(); mount_scene("{name}"); {after}</script>'
            )
            page = page.replace(body, mount)
            with open(os.path.join(out, f"{name}.dom.html"), "w") as f:
                f.write(page)
            subprocess.run(
                [
                    args.chrome,
                    f"--screenshot={os.path.join(out, f'{name}@{scale}x.dom.png')}",
                    f"--window-size={int(float(width))},{int(float(height))}",
                    f"--force-device-scale-factor={scale}",
                    "--virtual-time-budget=2000",
                    f"--user-data-dir={profile}",
                    *COMMON_FLAGS.get(platform.system(), []),
                    *gpu,
                    f"{served}/{name}.dom.html",
                ],
                check=True,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
        laid_out = []
        for name, category, width, height in scenes:
            with open(os.path.join(out, f"{name}@{scale}x.zgx.json")) as f:
                zgx = json.load(f)
            chrome = chrome_geometry(
                args.chrome,
                [f"--user-data-dir={profile}", *COMMON_FLAGS.get(platform.system(), []), *gpu],
                os.path.join(out, f"{name}.html"),
                width,
                height,
                scale,
            )
            with open(os.path.join(out, f"{name}@{scale}x.chrome.json"), "w") as f:
                json.dump(chrome, f)
            laid_out.append((name, category, offsets(zgx, chrome)))
        pairs = [("zgx against Chrome", "pixels", "zgx", "chrome")]
        if not args.skip_noise:
            pairs += [("noise floor: Chrome software against GPU raster", "noise floor", "chrome-sw", "chrome")]
        if served:
            pairs += [
                ("zgx-dom against Chrome", "dom", "dom", "chrome"),
                ("zgx-dom against zgx", "dom against zgx", "dom", "zgx"),
            ]
        for title, key, a, b in pairs:
            table = subprocess.run(
                [args.bin, "diff", out, scale, a, b],
                check=True,
                capture_output=True,
                text=True,
            ).stdout
            report.append(f"## {title}, {scale}x\n\n{table}")
            results[scale][key] = pixel_json(table)
        table, data = geometry_table(laid_out)
        report.append(f"## geometry: zgx against Chrome, device pixels, {scale}x\n\n{table}")
        results[scale]["geometry"] = data
    text = "\n".join(report)
    with open(os.path.join(out, "report.txt"), "w") as f:
        f.write(text)
    with open(os.path.join(out, "report.json"), "w") as f:
        json.dump(results, f, indent=1)
    print(text)
    print(f"pictures and report in {out}", file=sys.stderr)


if __name__ == "__main__":
    main()
