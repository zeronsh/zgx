#!/usr/bin/env python3
"""Chrome parity's regression guard: run.py's table against recorded baselines.

    guard.py check BASELINE RUN_DIR [--diffs DIR] [--report-only]
    guard.py bless BASELINE REPORT [REPORT...]

`check` compares a run of scripts/parity/run.py (its RUN_DIR: report.json
and the pictures) with BASELINE, scene by scene and scale by scale: zgx's
mean difference from Chrome and its geometry (boxes, baselines, glyph edges).
A scene that moved beyond its tolerance either way fails the check, as does a
scene the baseline doesn't know or one gone from the run. Worse needs a fix;
better needs blessing, so the gain stays locked in. It prints each failing
scene with its numbers (a Markdown table to $GITHUB_STEP_SUMMARY in CI) and,
with --diffs, writes the scene's zgx and Chrome pictures and a picture of
where they differ, for an artifact. --report-only reports the same as
warnings (CI's ZGX_PARITY_ENFORCE off): the exit status still says whether
anything moved, not to fail the job. --diffs always gets the run's
report.json and report.txt, to bless from.

`bless` writes BASELINE from one or more runs' report.json, made where CI
runs them (Ubuntu 26.04, lavapipe, the Chrome headless shell of
scripts/parity/chrome-version): each value is the runs' median, and its
tolerance covers the spread between them twice over, and at least the floors
below. Bless deliberately, with the change that moves a scene: from local
runs, or from a failed CI run's artifact (`parity-diff`, its report.json).
"""
import argparse
import json
import os
import platform
import shutil
import statistics
import struct
import sys
import zlib

# The least a value may move before it fails: run to run, zgx on lavapipe
# and Chrome's headless shell draw the same pixels, so these are headroom
# for a runner unlike the rig, well under what a real change moves (a pixel
# of text or an edge moves a scene's mean by tenths).
FLOOR = {"mean": 0.02, "far": 0.05, "edges": 0.05, "geometry": 0.05}
KINDS = ("boxes", "baselines", "glyphs")

# Differences zgx keeps on purpose, by the OS the guard runs on
# (`platform.system()`): a scene at a scale there is neither checked nor
# blessed, and the check says so. On macOS, Apple Color Emoji's advance and
# picture grow past its size at small sizes (Core Text's, as Skia asks it:
# 20 px for 16 px text), at the device pixel size Chrome lays text out in.
# zgx lays text out at its logical size, whatever the scale: at 2x the
# emoji's own size is past where they grow, and zgx matches Chrome.
KNOWN = {
    "Darwin": {
        (scene, scale): "Apple Color Emoji grows at small device sizes; zgx's layout is scale-free"
        for scene in ("text_emoji", "text_emoji_sizes")
        for scale in ("1", "1.25")
    },
}


def load(path):
    with open(path) as f:
        return json.load(f)


def values(report):
    """A run's guarded values: {scale: {scene: {name: value}}}."""
    out = {}
    for scale, tables in report.items():
        scenes = out.setdefault(scale, {})
        for name, row in tables["pixels"]["scenes"].items():
            scenes[name] = {"mean": row["mean"], "far": row["far"], "edges": row["edges"]}
        for name, row in tables.get("geometry", {}).get("scenes", {}).items():
            for kind in KINDS:
                if row.get(kind):
                    for stat in ("max", "mean"):
                        scenes.setdefault(name, {})[f"{kind}.{stat}"] = row[kind][stat]
    return out


def floor(name):
    return FLOOR.get(name, FLOOR["geometry"])


def known(scene, scale):
    """Why `scene` at `scale` isn't guarded on this OS (`KNOWN`), if it isn't."""
    return KNOWN.get(platform.system(), {}).get((scene, scale))


def bless(baseline, reports):
    runs = [values(load(path)) for path in reports]
    noise = {}
    for path in reports:
        for scale, tables in load(path).items():
            for name, row in tables.get("noise floor", {}).get("scenes", {}).items():
                noise.setdefault(scale, {})[name] = max(noise.get(scale, {}).get(name, 0), row["mean"])
    out = {"runs": len(runs), "scales": {}}
    for scale in runs[0]:
        for scene in runs[0][scale]:
            if known(scene, scale):
                continue
            for name in runs[0][scale][scene]:
                seen = [run[scale][scene][name] for run in runs if name in run.get(scale, {}).get(scene, {})]
                if len(seen) != len(runs):
                    sys.exit(f"{scene}@{scale}x {name}: in {len(seen)} of {len(runs)} runs")
                spread = max(seen) - min(seen)
                tolerance = max(2 * spread, floor(name), noise.get(scale, {}).get(scene, 0) if name == "mean" else 0)
                entry = out["scales"].setdefault(scale, {}).setdefault(scene, {})
                entry[name] = [round(statistics.median(seen), 4), round(tolerance, 4)]
    with open(baseline, "w") as f:
        json.dump(out, f, indent=1, sort_keys=True)
        f.write("\n")
    count = sum(len(s) for s in out["scales"].values())
    print(f"{baseline}: {count} scenes over {len(out['scales'])} scales, from {len(runs)} runs")


def check(baseline, run_dir, diffs, report_only=False):
    base = load(baseline)["scales"]
    run = values(load(os.path.join(run_dir, "report.json")))
    failures = []
    for scale in sorted(set(base) | set(run)):
        for scene in sorted(set(base.get(scale, {})) | set(run.get(scale, {}))):
            reason = known(scene, scale)
            if reason:
                print(f"{scene} at {scale}x: not checked here, a known difference ({reason})")
                continue
            want, got = base.get(scale, {}).get(scene), run.get(scale, {}).get(scene)
            if want is None:
                failures.append((scene, scale, "not in the baseline", "", "", ""))
                continue
            if got is None:
                failures.append((scene, scale, "gone from the run", "", "", ""))
                continue
            for name, (value, tolerance) in sorted(want.items()):
                now = got.get(name)
                if now is None:
                    failures.append((scene, scale, f"{name} gone", value, "", tolerance))
                elif abs(now - value) > tolerance + 1e-9:
                    way = "worse" if now > value else "better"
                    failures.append((scene, scale, f"{name} {way}", value, now, tolerance))
    # The run's report, to bless from, whatever moved (a report-only run's
    # too, and one where nothing did).
    if diffs:
        os.makedirs(diffs, exist_ok=True)
        shutil.copy(os.path.join(run_dir, "report.json"), diffs)
        shutil.copy(os.path.join(run_dir, "report.txt"), diffs)
    if not failures:
        print(f"Chrome parity: every scene within its tolerance of {baseline}")
        return 0
    lines = [
        "### Chrome parity moved" + (" (reported, not enforced)" if report_only else ""),
        "",
        "Scenes beyond their recorded tolerance (`scripts/parity/guard.py`). Worse: fix it. "
        "Better or deliberate: bless the baseline (`guard.py bless`, from this run's `parity-diff` "
        "artifact's report.json or local runs) in the same change.",
        "",
        "| scene | scale | what | baseline | now | tolerance |",
        "|---|---|---|---|---|---|",
    ]
    for scene, scale, what, value, now, tolerance in failures:
        lines.append(f"| {scene} | {scale}x | {what} | {value} | {now} | {tolerance} |")
        print(f"::{'warning' if report_only else 'error'} title=Chrome parity::{scene} at {scale}x: {what} (baseline {value}, now {now}, tolerance {tolerance})")
    text = "\n".join(lines)
    print(text)
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a") as f:
            f.write(text + "\n")
    if diffs:
        for scene, scale in sorted({(f[0], f[1]) for f in failures}):
            pictures = [os.path.join(run_dir, f"{scene}@{scale}x.{tag}.png") for tag in ("zgx", "chrome")]
            if not all(os.path.exists(p) for p in pictures):
                continue
            for p in pictures:
                shutil.copy(p, diffs)
            try:
                write_diff(*pictures, os.path.join(diffs, f"{scene}@{scale}x.diff.png"))
            except ValueError as error:
                print(f"{scene}@{scale}x: no diff picture ({error})")
        print(f"pictures of the scenes that moved in {diffs}")
    return 1


# PNG, without a library (CI's Python has none): 8-bit, not interlaced.

def read_png(path):
    with open(path, "rb") as f:
        data = f.read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"{path}: not a PNG")
    at, idat, header = 8, b"", None
    while at < len(data):
        length, kind = struct.unpack(">I4s", data[at:at + 8])
        body = data[at + 8:at + 8 + length]
        if kind == b"IHDR":
            header = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            idat += body
        at += 12 + length
    width, height, depth, color, _, _, interlace = header
    channels = {0: 1, 2: 3, 4: 2, 6: 4}.get(color)
    if depth != 8 or channels is None or interlace:
        raise ValueError(f"{path}: depth {depth}, colour type {color}, interlace {interlace}")
    raw, stride = zlib.decompress(idat), width * channels
    rows, previous, at = [], bytearray(stride), 0
    for _ in range(height):
        kind, line = raw[at], bytearray(raw[at + 1:at + 1 + stride])
        at += 1 + stride
        for i in range(stride):
            a = line[i - channels] if i >= channels else 0
            b = previous[i]
            c = previous[i - channels] if i >= channels else 0
            if kind == 1:
                line[i] = (line[i] + a) & 255
            elif kind == 2:
                line[i] = (line[i] + b) & 255
            elif kind == 3:
                line[i] = (line[i] + (a + b) // 2) & 255
            elif kind == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                line[i] = (line[i] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        rows.append([tuple(line[x * channels:x * channels + min(channels, 3)]) for x in range(width)])
        previous = line
    return width, height, rows


def write_diff(a_path, b_path, out):
    """Where two pictures differ: black where alike, brighter red the more."""
    wa, ha, a = read_png(a_path)
    wb, hb, b = read_png(b_path)
    if (wa, ha) != (wb, hb):
        raise ValueError(f"sizes {wa}x{ha} and {wb}x{hb}")
    raw = bytearray()
    for y in range(ha):
        raw.append(0)
        for x in range(wa):
            pa, pb = a[y][x], b[y][x]
            d = max(abs(p - q) for p, q in zip(pa + pa * (3 - len(pa)), pb + pb * (3 - len(pb))))
            v = min(255, d * 4)
            raw += bytes((v, v // 4, v // 4))

    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))

    with open(out, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n")
        f.write(chunk(b"IHDR", struct.pack(">IIBBBBB", wa, ha, 8, 2, 0, 0, 0)))
        f.write(chunk(b"IDAT", zlib.compress(bytes(raw), 6)))
        f.write(chunk(b"IEND", b""))


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="command", required=True)
    c = sub.add_parser("check", help="a run against the baseline")
    c.add_argument("baseline")
    c.add_argument("run_dir")
    c.add_argument("--diffs", help="where to write the moved scenes' pictures")
    c.add_argument("--report-only", action="store_true", help="warnings, not errors")
    b = sub.add_parser("bless", help="write the baseline from runs")
    b.add_argument("baseline")
    b.add_argument("reports", nargs="+", help="report.json files, or run directories")
    args = parser.parse_args()
    if args.command == "check":
        return check(args.baseline, args.run_dir, args.diffs, args.report_only)
    reports = [os.path.join(r, "report.json") if os.path.isdir(r) else r for r in args.reports]
    bless(args.baseline, reports)
    return 0


if __name__ == "__main__":
    sys.exit(main())
