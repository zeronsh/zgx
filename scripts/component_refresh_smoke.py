#!/usr/bin/env python3
"""Check timer-driven scrolling with native list prefetch (macOS and Linux).

Build zgx-desktop's component_workload example first. Keep its window visible;
this probe opens only its own windows and sends no input. This measures model
updates, not presented FPS. Short CVDisplayLink stop/start gaps on macOS used
to inflate the measured refresh period and stall the UI timer.
"""
import argparse
import json
import os
import pathlib
import subprocess
import time

ROOT = pathlib.Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=pathlib.Path, required=True)
    parser.add_argument("--output", type=pathlib.Path, required=True)
    parser.add_argument("--seconds", type=float, default=8)
    parser.add_argument("--repeats", type=int, default=3)
    args = parser.parse_args()
    if not 4 <= args.seconds <= 60 or args.repeats < 1:
        parser.error("seconds must be 4–60 and repeats positive")
    binary = args.binary.resolve(strict=True)
    args.output.mkdir(parents=True, exist_ok=True)
    env = {key: value for key, value in os.environ.items()
           if not key.startswith(("ZGX_", "ZGUI_", "UI_BENCH_"))}
    env.update(ZGX_RENDERER="gpu",
               ZGX_FONT_FILE=str(ROOT / "comparisons/fonts/DejaVuSans.ttf"),
               ZGX_SECONDS=str(args.seconds))
    results = []
    for repeat in range(args.repeats):
        for mode in ("scroll", "both"):
            path = args.output / f"{repeat:02d}-{mode}.log"
            row = {"mode": mode, "repeat": repeat, "passed": False}
            started = time.monotonic()
            with path.open("w") as log:
                try:
                    run = subprocess.run([str(binary)], env=dict(env, ZGX_MODE=mode),
                                         stdout=log, stderr=log, timeout=args.seconds + 15)
                    row["exit_code"] = run.returncode
                except subprocess.TimeoutExpired:
                    row["error"] = "application did not close on time"
            row["elapsed"] = time.monotonic() - started
            reports = []
            for line in path.read_text().splitlines():
                if line.startswith('{"framework":"zgx"'):
                    reports.append(json.loads(line))
            if len(reports) == 1:
                row.update(reports[0])
                row["updates_per_second"] = row["ticks"] / args.seconds
                row["passed"] = (row.get("exit_code") == 0
                                 and args.seconds <= row["elapsed"] <= args.seconds + 10
                                 and 58 <= row["updates_per_second"] <= 61
                                 and 19 < row["mounted_rows"] <= 256)
            results.append(row)
            (args.output / "results.json").write_text(json.dumps(results, indent=2) + "\n")
            print(json.dumps(row), flush=True)
    return 0 if all(row["passed"] for row in results) else 1


if __name__ == "__main__":
    raise SystemExit(main())
