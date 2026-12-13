#!/usr/bin/env python3
"""A gesture's motion over time on macOS, zgx against AppKit, from the frames
`scripts/macos_scroll_probe.py` captured (`--out DIR`, its feel tapes:
coast-slow, coast-fast, rubber, bounce, wheel).

Each run's frames are where the list stood on screen, frame by frame, from
the tape's start. Per tape and app (medians over rounds) it prints how far
the list went and where it came to rest, when it last moved, for a pull past
the top how far past it went and when it was back, for a wheel each notch's
step and how long the list took to make it; then how far zgx's motion stood
from AppKit's at its worst and on average (the median round of each, on a
4 ms grid from the tape's start).

    python3 scripts/macos_scroll_probe.py target/release --apps appkit,zgx \\
        --tapes coast-slow,coast-fast,rubber,bounce,wheel --out /tmp/feel
    python3 scripts/macos_scroll_feel.py /tmp/feel
"""

import statistics
import sys
from pathlib import Path


def frames(path: Path) -> list[tuple[float, float]]:
    """(seconds from the tape's start, points moved), the first frame 0,
    down the list positive; each frame's median height."""
    start, rows = None, []
    for line in path.read_text().splitlines():
        if line.startswith("# start"):
            start = float(line.split()[2])
        elif line and not line.startswith("#"):
            fields = line.split()
            offsets = sorted(float(v) for v in fields[1:])
            if offsets:
                rows.append((float(fields[0]), offsets[len(offsets) // 2]))
    if start is None or not rows:
        return []
    first = rows[0][1]
    return [(t - start, o - first) for t, o in rows]


def at(curve: list[tuple[float, float]], t: float) -> float:
    """Where the list stood at `t`: the last frame shown by then."""
    shown = curve[0][1]
    for when, where in curve:
        if when > t:
            break
        shown = where
    return shown


def notches(tape: Path) -> list[float]:
    return [float(l.split()[0]) / 1e3 for l in tape.read_text().splitlines() if " lines " in l]


def measures(curve: list[tuple[float, float]], tape: str, notch_times: list[float]) -> dict:
    moved = [(t, o) for (t, o), (_, before) in zip(curve[1:], curve) if abs(o - before) > 0.25]
    m = {"distance": curve[-1][1], "last_move_ms": (moved[-1][0] * 1e3) if moved else 0.0}
    if tape == "rubber" or tape == "bounce":
        # Past the top: positions above where the list started (negative).
        lowest = min(o for _, o in curve) if tape == "rubber" else None
        if tape == "bounce":
            top = min(o for _, o in curve)
            m["past_top"] = -top
            m["past_top_ms"] = next(t for t, o in curve if o == top) * 1e3
        else:
            m["past_top"] = -lowest
            m["past_top_ms"] = next(t for t, o in curve if o == lowest) * 1e3
            back = [t for t, o in curve if t * 1e3 > m["past_top_ms"] and abs(o) <= 0.5]
            m["back_ms"] = back[0] * 1e3 if back else -1
    if notch_times:
        steps, settles = [], []
        for i, n in enumerate(notch_times):
            until = notch_times[i + 1] if i + 1 < len(notch_times) else n + 0.5
            within = [(t, o) for t, o in curve if n <= t < until]
            before = at(curve, n - 0.001)
            if within:
                steps.append(within[-1][1] - before)
                changed = [t for (t, o), (_, b) in zip(within[1:], within) if abs(o - b) > 0.25]
                first = next((t for t, o in within if abs(o - before) > 0.25), None)
                settles.append(((changed[-1] if changed else first or n) - n) * 1e3 if first else -1)
        m["first_step"] = steps[0] if steps else 0
        m["burst_steps"] = sum(steps[5:]) if len(steps) > 5 else 0
        m["notch_settle_ms"] = statistics.median(settles[:5]) if settles else -1
    return m


def main() -> int:
    out = Path(sys.argv[1])
    scenes = Path(__file__).resolve().parent / "scroll_probe"
    tapes = sorted({p.name.split("-", 1)[1].rsplit("-", 1)[0] for p in out.glob("*-*-*.txt")})
    for tape in tapes:
        notch_times = notches(scenes / f"{tape}.tape") if (scenes / f"{tape}.tape").exists() else []
        curves = {}
        print(f"== {tape}")
        for app in ("appkit", "zgx", "zgx-drawables"):
            runs = [c for c in (frames(p) for p in sorted(out.glob(f"{app}-{tape}-*.txt"))) if c]
            if not runs:
                continue
            ms = [measures(c, tape, notch_times) for c in runs]
            row = {k: statistics.median(m[k] for m in ms) for k in ms[0]}
            print(f"  {app:<14}" + "  ".join(f"{k} {v:.1f}" for k, v in row.items()))
            # The median round by distance.
            curves[app] = sorted(runs, key=lambda c: c[-1][1])[len(runs) // 2]
        if "appkit" in curves:
            ref = curves["appkit"]
            end = max(ref[-1][0], 0.1)
            grid = [i * 0.004 for i in range(int(end / 0.004))]
            for app, curve in curves.items():
                if app == "appkit":
                    continue
                diffs = [at(curve, t) - at(ref, t) for t in grid]
                worst = max(range(len(diffs)), key=lambda i: abs(diffs[i]))
                print(f"  {app} - appkit: worst {diffs[worst]:+.1f} pt at {grid[worst] * 1e3:.0f} ms, "
                      f"mean |d| {statistics.mean(abs(d) for d in diffs):.1f} pt")
    return 0


if __name__ == "__main__":
    sys.exit(main())
