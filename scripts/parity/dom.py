#!/usr/bin/env python3
"""Chrome parity on the web: zgx-dom's DOM against each scene's own HTML, in one Chrome.

    cargo build -p zgx-gpu --example chrome_parity
    python3 scripts/parity/dom.py --chrome <chrome-headless-shell> [--out DIR]
        [--scales 1,2] [--only flex_chips,text_*] [--wasm-bindgen <bin>]

Each scene of crates/zgx-gpu/examples/chrome_parity/scenes.rs is mounted by
zgx-dom (examples/dom_parity.rs, built for wasm32 here) in a page with the
scene's own head (its font, its body), and drawn by the same Chrome as the
scene's hand-written HTML. Both run in one browser, so any difference is
how zgx-dom wrote a prop: one it left out or wrote wrong. Prints the pixel
table by category (`chrome_parity diff`, `dom` against `chrome`) and the
geometry table (boxes, baselines, glyphs), and writes report.txt and
report.json.
"""
import argparse
import functools
import html
import http.server
import importlib.util
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import threading

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
spec = importlib.util.spec_from_file_location("parity_run", os.path.join(ROOT, "scripts/parity/run.py"))
run = importlib.util.module_from_spec(spec)
spec.loader.exec_module(run)

# The scene's page with its body replaced by the mounted view; its geometry
# is measured once that shows (`mounted`), not at `load`, which comes first.
MOUNT = (
    '<body><script type="module">import init, {{ mount_scene }} from "./out/dom_parity.js";'
    'await init(); if (!mount_scene("{name}")) document.title = "unknown scene";'
    'setTimeout(() => dispatchEvent(new Event("mounted")), 50);</script></body>'
)


def build_wasm(out, wasm_bindgen):
    target = os.environ.get("CARGO_TARGET_DIR", os.path.join(ROOT, "target"))
    subprocess.run(
        ["cargo", "build", "--release", "--locked", "-p", "zgx-dom", "--example", "dom_parity",
         "--target", "wasm32-unknown-unknown"],
        check=True,
        cwd=ROOT,
    )
    subprocess.run(
        [wasm_bindgen, "--target", "web", "--no-typescript", "--out-dir", os.path.join(out, "out"),
         os.path.join(target, "wasm32-unknown-unknown/release/examples/dom_parity.wasm")],
        check=True,
    )


def serve(directory):
    """A local server for the pages (a module script doesn't load from file://)."""
    class Quiet(http.server.SimpleHTTPRequestHandler):
        def log_message(self, *_):
            pass

    handler = functools.partial(Quiet, directory=directory)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server, f"http://127.0.0.1:{server.server_address[1]}"


def chrome_flags():
    system = platform.system()
    return [*run.GPU_FLAGS.get(system, []), *run.COMMON_FLAGS.get(system, [])]


def shoot(chrome, profile, url, shot, width, height, scale):
    subprocess.run(
        [chrome, f"--screenshot={shot}", f"--window-size={int(float(width))},{int(float(height))}",
         f"--force-device-scale-factor={scale}", "--hide-scrollbars", "--virtual-time-budget=5000",
         f"--user-data-dir={profile}", *chrome_flags(), url],
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )


def geometry(chrome, profile, url, width, height, scale):
    dom = subprocess.run(
        [chrome, "--dump-dom", f"--window-size={int(float(width))},{int(float(height))}",
         f"--force-device-scale-factor={scale}", "--hide-scrollbars", "--virtual-time-budget=5000",
         f"--user-data-dir={profile}", *chrome_flags(), url + "#geometry"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    found = re.search(r'<pre id="geometry">(.*?)</pre>', dom, re.S)
    if not found:
        raise SystemExit(f"{url}: Chrome wrote no geometry")
    return json.loads(html.unescape(found.group(1)))


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--chrome", required=True, help="chrome-headless-shell")
    parser.add_argument(
        "--bin",
        default=os.path.join(os.environ.get("CARGO_TARGET_DIR", os.path.join(ROOT, "target")),
                             "debug", "examples", "chrome_parity"),
    )
    parser.add_argument("--wasm-bindgen", default="wasm-bindgen")
    parser.add_argument("--no-build", action="store_true", help="the wasm in OUT/out as it is")
    parser.add_argument("--out", default=None)
    parser.add_argument("--scales", default="1,2")
    parser.add_argument("--only", default="")
    args = parser.parse_args()
    out = os.path.abspath(args.out or tempfile.mkdtemp(prefix="dom-parity-"))
    os.makedirs(out, exist_ok=True)
    if not args.no_build:
        build_wasm(out, args.wasm_bindgen)
    profile = tempfile.mkdtemp(prefix="dom-parity-profile-")
    server, base = serve(out)
    report = [f"pictures and report in {out}", ""]
    results = {}
    try:
        for scale in args.scales.split(","):
            # The scenes' pages and list (and zgx's own pictures, unused here).
            subprocess.run([args.bin, "render", out, scale], check=True, capture_output=True,
                           env={**os.environ, "ZGX_PARITY_ONLY": args.only})
            with open(os.path.join(out, "scenes.tsv")) as f:
                scenes = [line.rstrip("\n").split("\t") for line in f if line.strip()]
            laid_out = []
            for name, category, width, height in scenes:
                with open(os.path.join(out, f"{name}.html")) as f:
                    page = f.read()
                dom_page = re.sub(r"<body>.*</body>", lambda _: MOUNT.format(name=name), page, flags=re.S)
                dom_page = dom_page.replace('addEventListener("load"', 'addEventListener("mounted"', 1)
                with open(os.path.join(out, f"{name}.dom.html"), "w") as f:
                    f.write(dom_page)
                for tag, file in (("chrome", f"{name}.html"), ("dom", f"{name}.dom.html")):
                    shoot(args.chrome, profile, f"{base}/{file}",
                          os.path.join(out, f"{name}@{scale}x.{tag}.png"), width, height, scale)
                ours = geometry(args.chrome, profile, f"{base}/{name}.dom.html", width, height, scale)
                theirs = geometry(args.chrome, profile, f"{base}/{name}.html", width, height, scale)
                for tag, laid in (("dom", ours), ("chrome", theirs)):
                    with open(os.path.join(out, f"{name}@{scale}x.{tag}.json"), "w") as f:
                        json.dump(laid, f)
                try:
                    laid_out.append((name, category, run.offsets(ours, theirs)))
                except SystemExit as missing:
                    report.append(f"{name}: {missing}")
            table = subprocess.run([args.bin, "diff", out, scale, "dom", "chrome"], check=True,
                                   capture_output=True, text=True).stdout
            geometry_text, geometry_data = run.geometry_table(laid_out)
            report += [f"## zgx-dom against Chrome, {scale}x", "", table,
                       f"## geometry: zgx-dom against Chrome, device pixels, {scale}x", "",
                       geometry_text]
            results[scale] = {"pixels": run.pixel_json(table), "geometry": geometry_data}
    finally:
        server.shutdown()
        shutil.rmtree(profile, ignore_errors=True)
    text = "\n".join(report)
    print(text)
    with open(os.path.join(out, "report.txt"), "w") as f:
        f.write(text)
    with open(os.path.join(out, "report.json"), "w") as f:
        json.dump(results, f, indent=1)


if __name__ == "__main__":
    sys.exit(main())
