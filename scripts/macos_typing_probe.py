#!/usr/bin/env python3
"""Typing on macOS, measured on screen: zgx's text field and editor against
AppKit's NSTextField and NSTextView.

Each run launches one app showing a focused field or editor
(scripts/typing_probe), lets scripts/macos_typing_probe.swift type into that
process alone and capture its window, and prints the probe's line: key to
glyph shown, refreshes late, keys merged into one frame, CPU and
instructions per key. zgx runs as an app does, without devtools. The apps
alternate over rounds, and the medians print at the end.

The probe takes the front, so it refuses to run unless the input has been
idle 20 minutes, and it fails a run if someone touches the machine during it.
Its own keys reset the system's idle time: each run's last key carries on to
the next (`ZGX_PROBE_OWN_INPUT_UNTIL`), so only input after it fails a run.

    python3 scripts/macos_typing_probe.py target/release --rounds 3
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
SCENES = ROOT / "typing_probe"
# The tapes run by default: the control each types into and the probe's tape
# (an editor's take a Return every 40 keys). Any other `field-…` or
# `editor-…` names the probe's tape after the control, as `field-burst-words`.
TAPES = {
    "field-burst": ("field", "burst"),
    "field-repeat": ("field", "repeat"),
    "editor-burst": ("editor", "burst-lines"),
    "editor-repeat": ("editor", "repeat-lines"),
}


def tape_of(name: str) -> tuple[str, str, list[str]]:
    """The control, the probe's tape, and the app's arguments: a number in
    the name (`editor-burst-words-mid-8000`) starts the control with that many
    characters of words, its caret in the middle."""
    if name in TAPES:
        return (*TAPES[name], [])
    mode, *parts = name.split("-")
    count = [part for part in parts if part.isdigit()]
    return mode, "-".join(part for part in parts if not part.isdigit()), count
MEASURES = ["keys", "shown", "lat_p50", "lat_p99", "lat_max", "late", "merged", "cpu", "cpu_p", "minstr", "ws_cpu"]


def build(out: Path) -> tuple[Path, Path]:
    probe, ref = out / "typing_probe", out / "typing_ref"
    for source, binary in [(ROOT / "macos_typing_probe.swift", probe), (SCENES / "TypingRef.swift", ref)]:
        subprocess.run(["swiftc", "-O", str(source), "-o", str(binary)], check=True)
    return probe, ref


def stop(app: subprocess.Popen) -> None:
    app.terminate()
    try:
        app.wait(5)
    except subprocess.TimeoutExpired:
        app.kill()
        app.wait()


# `own_input_until` carries on into the next run's, as this variable.
own_input_until = float(os.environ.get("ZGX_PROBE_OWN_INPUT_UNTIL", 0))


def run_probe(probe: Path, pid: int, tape: str, out: Path) -> dict:
    global own_input_until
    env = {**os.environ, "ZGX_PROBE_OWN_INPUT_UNTIL": repr(own_input_until)}
    try:
        # A run types for 10 s at most (60 s for a `-long` tape) and waits a
        # few more; one far past is stuck.
        limit = 120 if "long" in tape else 60
        run = subprocess.run([str(probe), str(pid), tape, str(out)], capture_output=True, text=True, env=env, timeout=limit)
    except subprocess.TimeoutExpired:
        return {"error": f"the probe ran past {limit} s"}
    line = run.stdout.strip().splitlines()
    result = json.loads(line[-1]) if line else {"error": "the probe printed nothing: " + run.stderr.strip()[:200]}
    if run.returncode == 4:
        return {"error": "someone used the machine during the run"}
    if "error" not in result:
        own_input_until = result["own_input_until"]
        if result["shown"] == 0:
            result = {"error": "no key showed (the field never had the keys)"}
    return result


def run_app(argv: list[str], probe: Path, tape: str, out: Path, env: dict) -> dict:
    log = open(out.with_suffix(".log"), "w")
    app = subprocess.Popen(argv, env={**os.environ, **env}, stdout=log, stderr=subprocess.STDOUT)
    try:
        # Shown and focused: a zgx app has its script mounted by then.
        time.sleep(3)
        if app.poll() is not None:
            return {"error": "the app exited: " + out.with_suffix(".log").read_text().strip()[:200]}
        return run_probe(probe, app.pid, tape_of(tape)[1], out)
    finally:
        stop(app)
        log.close()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("bins", type=Path, help="directory with zgx-run (target/release)")
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--apps", default="appkit,zgx")
    parser.add_argument("--tapes", default=",".join(TAPES))
    parser.add_argument("--env", action="append", default=[], help="APP=NAME=VALUE")
    parser.add_argument("--bins-for", action="append", default=[], help="APP=DIR: that app from another build")
    parser.add_argument("--out", type=Path, help="where each run's frames go (a new directory by default)")
    args = parser.parse_args()
    if sys.platform != "darwin":
        print("macOS only", file=sys.stderr)
        return 2
    out = args.out or Path(tempfile.mkdtemp(prefix="zgx-typing-probe-"))
    out.mkdir(parents=True, exist_ok=True)
    probe, ref = build(out)
    apps = args.apps.split(",")
    envs: dict[str, dict] = {app: {} for app in apps}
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
                mode, _, extra = tape_of(tape)
                if app == "appkit":
                    argv = [str(ref), mode, *extra]
                else:
                    argv = [str(bins_for.get(app, args.bins) / "zgx-run"), str(SCENES / mode), *extra]
                result = run_app(argv, probe, tape, path, envs[app])
                print(f"round {round} {app} {tape}: {json.dumps(result)}", flush=True)
                if "error" in result:
                    return 3
                results.setdefault((app, tape), []).append(result)
                time.sleep(1)
    print(f"\nmedians of {args.rounds} rounds (ms; frames in {out}):")
    print("app        tape           " + "".join(f"{m:>9}" for m in MEASURES))
    for (app, tape), runs in results.items():
        row = [statistics.median(run[m] for run in runs) for m in MEASURES]
        print(f"{app:<10} {tape:<14} " + "".join(f"{v:>9.1f}" for v in row))
    return 0


if __name__ == "__main__":
    signal.signal(signal.SIGINT, signal.default_int_handler)
    sys.exit(main())
