#!/usr/bin/env python3
"""A touchpad's and a wheel's scroll on Wayland, zgx against GTK 4, as each
moves over time: native Wayland clients of a headless Sway, a virtual
pointer (`wayland_pointer.py`) scrolling with two fingers at 120 Hz and
lifting them (axis stop), or turning a wheel's notches. Each app prints
where its list is as it moves: zgx's `scroll_feel` example (its offset) and
GTK 4's twin, `gtk4_scroll_ref.py` (where its rows are drawn, each frame,
overshoot included). Each gesture runs in a launch of its own, from the
top of the list:

- coast-slow, coast-fast: a flick of 100 ms at 1,000 and 6,000 px/s, lifted
  moving: how far it coasts, and for how long;
- rubber: pulled on past the top 10 px a frame for 300 ms, then lifted;
- bounce: down 600 px slowly, then a fling back up into the top;
- wheel: five notches 600 ms apart, then ten 40 ms apart.

Per gesture and app (medians over rounds) it prints how far the list went
and where it rests, when it last moved, how far past the top it went, a
notch's step, and how long a notch takes to settle; then how far zgx stood
from GTK at its worst and on average, on a 4 ms grid from the gesture's
start (the median round of each).

    cargo build -p zgx-desktop --example scroll_feel
    python3 scripts/linux_scroll_feel.py --zgx target/debug/examples/scroll_feel --output out

zgx runs as on a GTK desktop (`XDG_CURRENT_DESKTOP=GNOME`), where its
wheel is GTK's. `--check` (the scroll-feel smoke) flicks zgx alone and
turns its wheel, and fails unless a notch steps as GTK's did (`GTK_WHEEL`),
settles within 40 ms and leaves the list on a whole pixel, and unless it
coasts as far as GTK 4.22 did here, within a tenth (`GTK`), and for at
least three quarters as long, and its frames keep to the refresh: never
more than two moves within 2 ms (a coast's frames that drew nothing new
once came every 12 µs on Wayland).
"""
import argparse
import json
import os
import pathlib
import statistics
import subprocess
import tempfile
import threading
import time

from platform_smoke import stop
from sway_host import sway_config
from wayland_pointer import VirtualPointer

OUTPUT = (1280, 800)
GESTURES = ["coast-slow", "coast-fast", "rubber", "bounce", "wheel"]
# GTK 4.22.4's flicks in this rig (medians of 3 rounds, CI's image): how far,
# and when it last moved, in ms. Runs on other runners went 6% further.
GTK = {"coast-slow": (874., 1780.), "coast-fast": (5249., 2195.)}
# Its wheel in the same window: a notch's step, ten notches', and how long a
# notch takes to settle (ms), at most.
GTK_WHEEL = (62., 630., 40.)


def gesture(pointer, name):
    """Plays `name`; returns its start (CLOCK_MONOTONIC) and, for the wheel,
    each notch's time from it."""
    start = time.monotonic()
    notches = []
    if name == "coast-slow":
        pointer.swipe(dy=1000 / 120, frames=12)
    elif name == "coast-fast":
        pointer.swipe(dy=6000 / 120, frames=12)
    elif name == "rubber":
        pointer.swipe(dy=-10, frames=36)
    elif name == "bounce":
        pointer.swipe(dy=5, frames=120)
        time.sleep(.75)
        pointer.swipe(dy=-40, frames=10)
    elif name == "wheel":
        for i in range(15):
            due = start + (i * .6 if i < 5 else 3.5 + (i - 5) * .04)
            time.sleep(max(0., due - time.monotonic()))
            notches.append(time.monotonic() - start)
            pointer.wheel(notches=1)
    return start, notches


def curve(lines, start):
    rows = []
    for line in lines:
        fields = line.split()
        if len(fields) == 3 and fields[0] == "SCROLL":
            rows.append((float(fields[1]) - start, float(fields[2])))
    before = [o for t, o in rows if t < 0]
    first = before[-1] if before else 0.
    return [(t, o - first) for t, o in rows if t >= 0]


def at(points, t):
    shown = 0.
    for when, where in points:
        if when > t:
            break
        shown = where
    return shown


def measures(points, name, notches):
    m = {"distance": points[-1][1] if points else 0., "last_move_ms": points[-1][0] * 1e3 if points else 0.}
    if name in ("rubber", "bounce"):
        # Past the top: above where the list started, at its top (0).
        m["past_top"] = max(0., -min((o for _, o in points), default=0.))
    if notches:
        steps, settles = [], []
        for i, n in enumerate(notches):
            until = notches[i + 1] if i + 1 < len(notches) else n + .6
            within = [(t, o) for t, o in points if n <= t < until]
            before = at(points, n - .001)
            if within:
                steps.append(within[-1][1] - before)
                settles.append((within[-1][0] - n) * 1e3)
        m["first_step"] = steps[0] if steps else 0.
        m["burst_steps"] = sum(steps[5:])
        m["notch_settle_ms"] = statistics.median(settles[:5]) if settles else -1.
    return m


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--zgx", type=pathlib.Path, required=True, help="the scroll_feel example")
    parser.add_argument("--output", type=pathlib.Path, required=True)
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--gestures", default=",".join(GESTURES))
    parser.add_argument("--check", action="store_true", help="zgx's flicks against GTK's, or fail")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    apps = {"gtk4": ["python3", str(pathlib.Path(__file__).with_name("gtk4_scroll_ref.py"))],
            "zgx": [str(args.zgx.resolve())]}
    if args.check:
        apps.pop("gtk4")
        args.rounds, args.gestures = 1, ",".join([*GTK, "wheel"])
    results = {}
    for round in range(args.rounds):
        for name in args.gestures.split(","):
            for app in (list(apps) if round % 2 == 0 else list(apps)[::-1]):
                with tempfile.TemporaryDirectory(prefix="zgx-feel-") as private:
                    os.chmod(private, 0o700)
                    env = dict(os.environ, XDG_RUNTIME_DIR=private, WLR_BACKENDS="headless",
                               WLR_RENDERER="pixman", WLR_LIBINPUT_NO_DEVICES="1", GDK_BACKEND="wayland",
                               WINIT_UNIX_BACKEND="wayland",
                               # A GTK desktop's, where zgx's wheel is GTK's.
                               XDG_CURRENT_DESKTOP="GNOME")
                    for key in ("DISPLAY", "WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS"):
                        env.pop(key, None)
                    config = pathlib.Path(private, "sway.conf")
                    sway_config(config, "output * mode %dx%d\ndefault_border none\n"
                                "for_window [app_id=\".*\"] floating enable, move position 0 0\n"
                                "for_window [title=\".*\"] floating enable, move position 0 0\n" % OUTPUT)
                    log = (args.output / f"{app}-{name}-{round}-sway.log").open("w")
                    sway = subprocess.Popen(["sway", "--unsupported-gpu", "-c", str(config)], env=env,
                                            stdout=log, stderr=log)
                    app_proc = None
                    try:
                        deadline = time.monotonic() + 10
                        while not [p for p in pathlib.Path(private).glob("wayland-*") if p.suffix != ".lock"]:
                            if time.monotonic() > deadline:
                                raise RuntimeError("sway did not start")
                            time.sleep(.05)
                        display = next(p.name for p in pathlib.Path(private).glob("wayland-*")
                                       if p.suffix != ".lock")
                        env["WAYLAND_DISPLAY"] = display
                        app_proc = subprocess.Popen(apps[app], env=env, stdout=subprocess.PIPE,
                                                    stderr=subprocess.STDOUT, text=True)
                        lines = []
                        threading.Thread(target=lambda: lines.extend(app_proc.stdout), daemon=True).start()
                        time.sleep(4)
                        pointer = VirtualPointer(private, display)
                        pointer.move_to(300, 250, *OUTPUT)
                        time.sleep(.5)
                        start, notches = gesture(pointer, name)
                        time.sleep(3)
                        pointer.close()
                        (args.output / f"{app}-{name}-{round}.log").write_text("".join(lines))
                        points = curve(list(lines), start)
                        if not points:
                            print(f"round {round} {app} {name}: no motion", flush=True)
                            continue
                        m = measures(points, name, notches)
                        print(f"round {round} {app} {name}: {json.dumps({k: round_(v) for k, v in m.items()})}",
                              flush=True)
                        results.setdefault((name, app), []).append((m, points))
                    finally:
                        if app_proc:
                            stop(app_proc)
                        stop(sway)
    for name in args.gestures.split(","):
        print(f"== {name}")
        curves = {}
        for app in apps:
            runs = results.get((name, app), [])
            if not runs:
                continue
            row = {k: statistics.median(m[k] for m, _ in runs) for k in runs[0][0]}
            print(f"  {app:<6}" + "  ".join(f"{k} {v:.1f}" for k, v in row.items()))
            curves[app] = sorted((p for _, p in runs), key=lambda p: p[-1][1])[len(runs) // 2]
        if len(curves) == 2:
            ref, mine = curves["gtk4"], curves["zgx"]
            end = max(ref[-1][0], mine[-1][0], .1)
            grid = [i * .004 for i in range(int(end / .004))]
            diffs = [at(mine, t) - at(ref, t) for t in grid]
            worst = max(range(len(diffs)), key=lambda i: abs(diffs[i]))
            print(f"  zgx - gtk4: worst {diffs[worst]:+.1f} px at {grid[worst] * 1e3:.0f} ms, "
                  f"mean |d| {statistics.mean(abs(d) for d in diffs):.1f} px")
    if args.check:
        failed = []
        for name, (far, long) in GTK.items():
            runs = results.get((name, "zgx"))
            if not runs:
                failed.append(f"{name}: zgx never moved")
                continue
            m, points = runs[0]
            times = [t for (t, o), (_, before) in zip(points[1:], points) if o != before]
            spun = max((sum(1 for u in times[i:i + 3] if u - t < .002) for i, t in enumerate(times)), default=0)
            if spun > 2:
                failed.append(f"{name}: {spun} moves within 2 ms, faster than any refresh")
            if abs(m["distance"] - far) > far / 10:
                failed.append(f"{name}: coasted {m['distance']:.0f} px, GTK {far:.0f}")
            if m["last_move_ms"] < long * .75:
                failed.append(f"{name}: stopped at {m['last_move_ms']:.0f} ms, GTK {long:.0f}")
        wheel = results.get(("wheel", "zgx"))
        if not wheel:
            failed.append("wheel: zgx never moved")
        else:
            m = wheel[0][0]
            step, burst, settle = GTK_WHEEL
            if abs(m["first_step"] - step) > 2:
                failed.append(f"wheel: a notch stepped {m['first_step']:.0f} px, GTK {step:.0f}")
            if abs(m["burst_steps"] - burst) > 20:
                failed.append(f"wheel: ten notches stepped {m['burst_steps']:.0f} px, GTK {burst:.0f}")
            if abs(m["distance"] - int(m["distance"] + .5)) > .01:
                failed.append(f"wheel: rests at {m['distance']:.3f} px, between pixels")
            if m["notch_settle_ms"] > settle:
                failed.append(f"wheel: a notch settled in {m['notch_settle_ms']:.0f} ms, GTK's at once")
        if failed:
            raise SystemExit("scroll feel: " + "; ".join(failed))
        print("scroll feel: zgx coasts as GTK 4 does")


def round_(v):
    return round(v, 1)


if __name__ == "__main__":
    main()
