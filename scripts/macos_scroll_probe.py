#!/usr/bin/env python3
"""Scrolling on screen on macOS: zgx against AppKit, by what the screen shows.

Builds `scripts/macos_scroll_probe.swift` and AppKit's stripes
(`scripts/scroll_probe/StripesRef.swift`), then, for each round, runs each
app on each tape (`scripts/scroll_probe/*.tape`) under the probe, alternating
the apps so a slow minute of the machine falls on all of them, and prints the
median of each measure per app and tape (`docs/validation.md`, "macOS
scrolling on screen").

    cargo build --release --locked -p zgx-run --bin zgx-run -p zgx-script --bin zgx
    python3 scripts/macos_scroll_probe.py target/release --rounds 3

Apps: `appkit` (an NSTableView in an NSScrollView, the gesture posted to its
own process), `zgx` (zgx's live-scroll path as it ships: tiles),
`zgx-drawables` (live scrolls through drawables, `ZGX_SCROLL_DRAWABLES=1`).
Tapes: `steady` and `fling` (wheel gestures), `anim-scroll` and `anim-move`
(steady animations, no input; `--tapes anim-scroll,anim-move`);
`--env APP=K=V` adds a variable to an app's runs (`--env
zgx=ZGX_PRESENT_LOG=1`), and `--bins-for APP=DIR` runs a zgx app of
another build (`--apps appkit,zgx,zgx-main --bins-for zgx-main=...`), to
alternate two builds. The probe refuses
to run unless the input has been idle 20 minutes, and fails a run someone
touched the machine during (exit 3): its windows take the front. AppKit's
tape is posted to its process, which the system counts as input: the probe
counts it as its own, so input during that tape goes unseen.
"""

import argparse
import json
import os
import signal
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent
SCENES = ROOT / "scroll_probe"
TAPES = {"steady": 12, "fling": 6}
# Feel: a gesture's motion over time, against AppKit's (`scripts/
# macos_scroll_feel.py` compares the frames): a flick's coast, slow and
# fast; a pull past the top and its spring back; a fling into the top and
# its bounce; a wheel's notches, apart and in a burst.
TAPES |= {"coast-slow": 4, "coast-fast": 6, "rubber": 4, "bounce": 6, "wheel": 6}
# Steady animations, no input: an animated list offset (zgx: `anime.animate`
# on its `offset` state; AppKit: the clip view's animator) and a transform
# (zgx: `anime.animate` on `y`; AppKit: a Core Animation position animation),
# each 9,600 points in 10 s, linear.
ANIMATIONS = {"anim-scroll": ("anim_scroll", 12), "anim-move": ("anim_move", 12)}
MEASURES = ["frames", "missed", "torn", "backward", "p2p_p50", "p2p_p99", "lat_p50", "lat_p99", "judder_p50", "judder_p99", "cpu", "ws_cpu"]


def build(out: Path) -> tuple[Path, Path]:
    probe, ref = out / "scroll_probe", out / "stripes_ref"
    for source, binary in [(ROOT / "macos_scroll_probe.swift", probe), (SCENES / "StripesRef.swift", ref)]:
        subprocess.run(["swiftc", "-O", str(source), "-o", str(binary)], check=True)
    return probe, ref


def wait_for(predicate, seconds: float) -> bool:
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if predicate():
            return True
        time.sleep(0.25)
    return False


def stop(app: subprocess.Popen) -> None:
    app.terminate()
    try:
        app.wait(5)
    except subprocess.TimeoutExpired:
        app.kill()
        app.wait()


# The end of the last tape posted to a process (host seconds): the input
# the probe sees until then was its own (`--own-input`). A run's last
# `own_input_until` carries on into the next run's, as this variable.
own_input_until = float(os.environ.get("ZGX_PROBE_OWN_INPUT_UNTIL", 0))


def cpu_seconds(pid: int) -> float:
    """A process's CPU time so far (`ps`, which reads any user's)."""
    out = subprocess.run(["ps", "-o", "time=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
    if not out:
        return 0.0
    minutes, seconds = out.split(":") if ":" in out else ("0", out)
    return float(minutes) * 60 + float(seconds)


def window_server() -> int:
    for line in subprocess.run(["ps", "-axo", "pid=,comm="], capture_output=True, text=True).stdout.splitlines():
        pid, comm = line.split(None, 1)
        if comm.endswith("/WindowServer"):
            return int(pid)
    return 0


def run_probe(probe: Path, pid: int, tape: str, out: Path, extra: list[str], command: list[str]) -> dict:
    global own_input_until
    seconds, tape_path = (ANIMATIONS[tape][1], "-") if tape in ANIMATIONS else (TAPES[tape], str(SCENES / f"{tape}.tape"))
    args = [str(probe), str(pid), str(seconds), tape_path, str(out), *extra, "--", *command]
    env = {**os.environ, "ZGX_PROBE_OWN_INPUT_UNTIL": repr(own_input_until)}
    # The app's CPU and the window server's over the probe's run, in % of a core.
    ws = window_server()
    began, app0, ws0 = time.monotonic(), cpu_seconds(pid), cpu_seconds(ws)
    run = subprocess.run(args, capture_output=True, text=True, env=env)
    wall = time.monotonic() - began
    app_cpu, ws_cpu = (cpu_seconds(pid) - app0) / wall * 100, (cpu_seconds(ws) - ws0) / wall * 100
    line = run.stdout.strip().splitlines()
    result = json.loads(line[-1]) if line else {"error": "the probe printed nothing"}
    if run.returncode == 4:
        return {"error": "someone used the machine during the run"}
    if "error" not in result:
        own_input_until = result["own_input_until"]
        result["cpu"], result["ws_cpu"] = app_cpu, ws_cpu
    if "error" not in result and result.get("frames", 0) < 10:
        # A run that never scrolled measures nothing.
        result = {"error": f"only {result.get('frames')} frames moved"}
    return result


def run_zgx(bins: Path, probe: Path, tape: str, out: Path, env: dict) -> dict:
    zgx = [str(bins / "zgx"), "inspect"]
    log = open(out.with_suffix(".log"), "w")
    app = subprocess.Popen(
        [str(bins / "zgx-run"), str(SCENES / (ANIMATIONS[tape][0] if tape in ANIMATIONS else "stripes"))],
        env={**os.environ, "ZGX_INSPECT_SOCKET": "1", **env},
        stdout=log,
        stderr=subprocess.STDOUT,
    )
    try:
        inspect = [*zgx, "--app", str(app.pid)]
        ready = wait_for(
            lambda: subprocess.run([*inspect, "wait", "#stripes", "--timeout", "1000"], capture_output=True).returncode == 0,
            30,
        )
        if not ready:
            return {"error": "zgx's stripes never showed"}
        time.sleep(2)
        if tape in ANIMATIONS:
            return run_probe(probe, app.pid, tape, out, [], [*inspect, "set", "go", "1"])
        replay = [*inspect, "replay", "#stripes", str(SCENES / f"{tape}.tape")]
        return run_probe(probe, app.pid, tape, out, [], replay)
    finally:
        stop(app)
        log.close()


def run_appkit(ref: Path, probe: Path, tape: str, out: Path, env: dict) -> dict:
    log_path = out.with_suffix(".log")
    log = open(log_path, "w")
    what = tape if tape in ANIMATIONS else str(SCENES / f"{tape}.tape")
    app = subprocess.Popen([str(ref), what], env={**os.environ, **env}, stdout=log, stderr=subprocess.STDOUT)
    try:
        if not wait_for(lambda: "ready" in log_path.read_text(), 10):
            return {"error": "AppKit's stripes never showed: " + log_path.read_text().strip()}
        time.sleep(2)
        play = ["/bin/kill", "-USR1", str(app.pid)]
        own = [] if tape in ANIMATIONS else ["--own-input"]
        return run_probe(probe, app.pid, tape, out, ["--start-log", str(log_path), *own], play)
    finally:
        stop(app)
        log.close()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("bins", type=Path, help="directory with zgx-run and zgx (target/release)")
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--apps", default="appkit,zgx,zgx-drawables")
    parser.add_argument("--tapes", default="steady,fling")
    parser.add_argument("--env", action="append", default=[], help="APP=NAME=VALUE")
    parser.add_argument("--bins-for", action="append", default=[], help="APP=DIR: that app from another build")
    parser.add_argument("--out", type=Path, help="where each run's frames go (a new directory by default)")
    args = parser.parse_args()
    if sys.platform != "darwin":
        print("macOS only", file=sys.stderr)
        return 2
    out = args.out or Path(tempfile.mkdtemp(prefix="zgx-scroll-probe-"))
    out.mkdir(parents=True, exist_ok=True)
    probe, ref = build(out)
    apps = args.apps.split(",")
    envs: dict[str, dict] = {app: {} for app in apps}
    envs.setdefault("zgx-drawables", {})["ZGX_SCROLL_DRAWABLES"] = "1"
    for item in args.env:
        app, assignment = item.split("=", 1)
        name, value = assignment.split("=", 1)
        envs.setdefault(app, {})[name] = value
    bins_for = {app: Path(path) for app, path in (item.split("=", 1) for item in args.bins_for)}
    results: dict[tuple[str, str], list[dict]] = {}
    for round in range(args.rounds):
        # Alternate: each round starts one app later.
        order = apps[round % len(apps):] + apps[: round % len(apps)]
        for app in order:
            for tape in args.tapes.split(","):
                path = out / f"{app}-{tape}-{round}.txt"
                for attempt in range(3):
                    if app == "appkit":
                        result = run_appkit(ref, probe, tape, path, envs[app])
                    else:
                        result = run_zgx(bins_for.get(app, args.bins), probe, tape, path, envs[app])
                    # Another app's window came over this one (an overlay
                    # ordered front): try again once it has gone.
                    if "isn't presenting" not in result.get("error", ""):
                        break
                    print(f"round {round} {app} {tape}: covered, again in 30 s", flush=True)
                    time.sleep(30)
                print(f"round {round} {app} {tape}: {json.dumps(result)}", flush=True)
                if "error" in result:
                    return 3
                results.setdefault((app, tape), []).append(result)
                time.sleep(1)
    print(f"\nmedians of {args.rounds} rounds (ms; frames in {out}):")
    print("app        tape        " + "".join(f"{m:>11}" for m in MEASURES))
    for (app, tape), runs in results.items():
        row = [statistics.median(run[m] for run in runs) for m in MEASURES]
        print(f"{app:<10} {tape:<11} " + "".join(f"{v:>11.1f}" for v in row))
    return 0


if __name__ == "__main__":
    signal.signal(signal.SIGINT, signal.default_int_handler)
    sys.exit(main())
