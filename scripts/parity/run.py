#!/usr/bin/env python3
"""Chrome parity: zgx's GPU renderer against headless Chrome on this machine.

Renders every scene of `crates/zgx-gpu/examples/chrome_parity.rs` with zgx
(offscreen, on the real GPU) and with Chrome's headless shell, twice: GPU
raster (the reference, as Chrome draws on screen) and software raster. Prints
two tables per scale, by scene and by category: zgx against Chrome, and
Chrome's software raster against its GPU raster (the noise floor: a
difference below it is Chrome's own).

    cargo build -p zgx-gpu --example chrome_parity
    python3 scripts/parity/run.py --chrome <chrome-headless-shell> [--out DIR]

Compare each OS's zgx with Chrome on the same OS. See docs/validation.md.
"""
import argparse
import os
import platform
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
# GPU raster as Chrome draws on screen there: ANGLE on Metal on macOS, on GL
# on Linux (Chrome's default there; headless falls back to software raster
# without them).
GPU_FLAGS = {
    "Darwin": ["--use-angle=metal", "--enable-gpu-rasterization"],
    "Linux": ["--use-angle=gl", "--enable-gpu-rasterization", "--ignore-gpu-blocklist"],
}
# Ubuntu's AppArmor leaves an unpacked Chrome no sandbox; it loads only the
# pages this writes.
COMMON_FLAGS = {"Linux": ["--no-sandbox"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--chrome", required=True, help="chrome-headless-shell")
    parser.add_argument(
        "--bin",
        default=os.path.join(
            os.environ.get("CARGO_TARGET_DIR", os.path.join(ROOT, "target")),
            "debug",
            "examples",
            "chrome_parity",
        ),
    )
    parser.add_argument("--out", default=None, help="where the pictures go")
    parser.add_argument("--scales", default="1,2")
    args = parser.parse_args()
    out = os.path.abspath(args.out or tempfile.mkdtemp(prefix="chrome-parity-"))
    gpu = GPU_FLAGS.get(platform.system(), [])
    profile = tempfile.mkdtemp(prefix="chrome-parity-profile-")
    report = []
    for scale in args.scales.split(","):
        drawn = subprocess.run(
            [args.bin, "render", out, scale], check=True, capture_output=True, text=True
        )
        if not report:
            report += [line for line in drawn.stderr.splitlines() if line.startswith("zgx on")] + [""]
        with open(os.path.join(out, "scenes.tsv")) as f:
            scenes = [line.rstrip("\n").split("\t") for line in f if line.strip()]
        for name, _category, width, height in scenes:
            for tag, flags in (("chrome", gpu), ("chrome-sw", ["--disable-gpu"])):
                shot = os.path.join(out, f"{name}@{scale}x.{tag}.png")
                subprocess.run(
                    [
                        args.chrome,
                        f"--screenshot={shot}",
                        f"--window-size={int(float(width))},{int(float(height))}",
                        f"--force-device-scale-factor={scale}",
                        "--hide-scrollbars",
                        "--virtual-time-budget=2000",
                        f"--user-data-dir={profile}",
                        *COMMON_FLAGS.get(platform.system(), []),
                        *flags,
                        "file://" + os.path.join(out, f"{name}.html"),
                    ],
                    check=True,
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                )
        for title, a in (("zgx against Chrome", "zgx"), ("noise floor: Chrome software against GPU raster", "chrome-sw")):
            table = subprocess.run(
                [args.bin, "diff", out, scale, a, "chrome"],
                check=True,
                capture_output=True,
                text=True,
            ).stdout
            report.append(f"## {title}, {scale}x\n\n{table}")
    text = "\n".join(report)
    with open(os.path.join(out, "report.txt"), "w") as f:
        f.write(text)
    print(text)
    print(f"pictures and report in {out}", file=sys.stderr)


if __name__ == "__main__":
    main()
