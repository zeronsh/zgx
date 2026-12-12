#!/usr/bin/env python3
"""Chrome parity of the DOM target: the chrome_parity scenes mounted by
zgx-dom as a page's elements, drawn by Chrome, against the same reference
pages run.py measures zgx's GPU renderer with.

Each scene's reference page (`chrome_parity render`) becomes a second page
with the same head (its fonts, its body's size and ground) whose body is
zgx-dom's mount of the scene's view (crates/zgx-dom/examples/dom_parity.rs),
served from this machine.
Chrome draws both in GPU raster at each scale, and `chrome_parity diff`
compares them: the mean difference of a channel, the share of pixels more
than 2 apart and the mean along edges, by scene and by category. zgx's own
picture is compared too, for the two targets side by side.

    cargo build -p zgx-gpu --example chrome_parity
    cargo build --release -p zgx-dom --example dom_parity --target wasm32-unknown-unknown
    python3 scripts/parity/dom.py --chrome <chrome-headless-shell> [--out DIR]
        [--scales 1,1.25,2] [--only flex_chips,shadows,text_*]

`WASM_BINDGEN` names wasm-bindgen (Cargo.lock's version), else the one on PATH.

On macOS both pages are drawn with desktop Chrome's generic families, as
run.py draws its pages (`cdp.py`): the headless shell's own sans-serif is
Arial, desktop Chrome's Helvetica.
"""
import argparse
import functools
import http.server
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import threading

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import run  # noqa: E402

TARGET = os.environ.get("CARGO_TARGET_DIR", os.path.join(run.ROOT, "target"))


def bindgen(wasm, out):
    """dom_parity's module and its glue (`dom_parity.js`), for a page."""
    subprocess.run(
        [os.environ.get("WASM_BINDGEN", "wasm-bindgen"), wasm, "--target", "web",
         "--no-typescript", "--out-dir", out, "--out-name", "dom_parity"],
        check=True,
    )


def serve(out):
    """`out` over HTTP on this machine alone: a module script and its wasm
    don't load from a file. Returns the server's base URL."""
    handler = functools.partial(Quiet, directory=out)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return f"http://127.0.0.1:{server.server_address[1]}/"


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *_):
        pass


# The scene mounted (the page's module has run), its fonts loaded and two
# frames drawn after.
MOUNTED = (
    "new Promise(done => { const read = () => document.body.children.length > 1"
    " ? document.fonts.ready.then(() => requestAnimationFrame(() => requestAnimationFrame(done)))"
    " : setTimeout(read, 20); read(); })"
)


def shot(chrome, flags, url, path, width, height, scale, profile):
    """As run.screenshot, of a URL."""
    if run.FAMILIES:
        page = run.cdp.Page(
            chrome, [f"--user-data-dir={profile}", *run.COMMON_FLAGS.get(platform.system(), []), *flags],
            width, height, scale,
        )
        try:
            page.show(url, run.FAMILIES)
            page.evaluate(MOUNTED)
            with open(path, "wb") as f:
                f.write(page.screenshot())
        finally:
            page.close()
        return
    subprocess.run(
        [chrome, f"--screenshot={path}", f"--window-size={int(float(width))},{int(float(height))}",
         f"--force-device-scale-factor={scale}", "--hide-scrollbars", "--virtual-time-budget=5000",
         f"--user-data-dir={profile}", *run.COMMON_FLAGS.get(platform.system(), []), *flags, url],
        check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
    )


def dom_page(reference, name):
    """The reference page with zgx-dom's mount of scene `name` as its body."""
    with open(reference) as f:
        page = f.read()
    body = (
        '<body><script type="module">import init, { mount_scene } from "./dom_parity.js";'
        f"await init();if (!mount_scene({json.dumps(name)})) throw new Error('no scene');</script></body>"
    )
    return re.sub(r"<body>.*</body>", lambda _: body, page, flags=re.S)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--chrome", required=True, help="chrome-headless-shell")
    parser.add_argument("--bin", default=os.path.join(TARGET, "debug", "examples", "chrome_parity" + (".exe" if platform.system() == "Windows" else "")))
    parser.add_argument("--wasm", default=os.path.join(TARGET, "wasm32-unknown-unknown", "release", "examples", "dom_parity.wasm"))
    parser.add_argument("--out", default=None, help="where the pictures go")
    parser.add_argument("--scales", default="1,1.25,2")
    parser.add_argument("--only", default="", help="as run.py's")
    args = parser.parse_args()
    if platform.system() == "Darwin":
        run.FAMILIES = run.cdp.mac_font_families()
    out = os.path.abspath(args.out or tempfile.mkdtemp(prefix="dom-parity-"))
    os.makedirs(out, exist_ok=True)
    profile = tempfile.mkdtemp(prefix="dom-parity-profile-")
    gpu = run.GPU_FLAGS.get(platform.system(), [])
    report = [f"Chrome raster: gpu (its probe differs from software raster's by {run.check_gpu_raster(args.chrome, out, profile)})"]
    bindgen(args.wasm, out)
    base = serve(out)
    results = {}
    for scale in args.scales.split(","):
        subprocess.run([args.bin, "render", out, scale], check=True, capture_output=True,
                       env={**os.environ, "ZGX_PARITY_ONLY": args.only})
        with open(os.path.join(out, "scenes.tsv")) as f:
            scenes = [line.rstrip("\n").split("\t") for line in f if line.strip()]
        for name, _category, width, height in scenes:
            reference = os.path.join(out, f"{name}.html")
            page = os.path.join(out, f"{name}.dom.html")
            with open(page, "w") as f:
                f.write(dom_page(reference, name))
            run.screenshot(args.chrome, gpu, reference, os.path.join(out, f"{name}@{scale}x.chrome.png"),
                           width, height, scale, profile)
            shot(args.chrome, gpu, base + f"{name}.dom.html", os.path.join(out, f"{name}@{scale}x.dom.png"),
                 width, height, scale, profile)
        results[scale] = {}
        for title, tag in (("zgx-dom (Chrome drawing its elements) against Chrome", "dom"),
                           ("zgx's GPU renderer against Chrome", "zgx")):
            table = subprocess.run([args.bin, "diff", out, scale, tag, "chrome"], check=True,
                                   capture_output=True, text=True).stdout
            report.append(f"## {title}, {scale}x\n\n{table}")
            results[scale][tag] = run.pixel_json(table)
    shutil.rmtree(profile, ignore_errors=True)
    text = "\n".join(report)
    with open(os.path.join(out, "dom-report.txt"), "w") as f:
        f.write(text)
    with open(os.path.join(out, "dom-report.json"), "w") as f:
        json.dump(results, f, indent=1)
    print(text)
    print(f"pictures and report in {out}", file=sys.stderr)


if __name__ == "__main__":
    main()
