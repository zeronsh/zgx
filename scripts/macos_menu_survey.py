#!/usr/bin/env python3
"""What AppKit's menus do with the pointer and keys, read on CI's macOS runner.

    python3 scripts/macos_menu_survey.py --output DIR

Builds scripts/macos_menu_survey/menu_survey.swift and runs it: an NSMenu
with two submenus, popped up in a window of its own, driven with the real
pointer and keys (posted CGEvents), each open, close and highlight timed by
the menu's own delegate. It reads:
  open_ms, close_ms     how long a hovered item takes to open its submenu
                        (none other open), and an open one to close once
                        the pointer is on an item without one
  switch_*_ms           from one submenu's item straight to another's: when
                        the first closes and the second opens
  aim_fast, aim_slow    the pointer going from Beta to an item of its
                        submenu below Gamma's row, across Gamma, in 150 ms
                        and in 1.5 s: whether Beta's submenu stays open
                        (the safe triangle) and what is highlighted
  aim_stop_on_sibling   the same, stopping on Gamma part of the way: how
                        long until Gamma's takes over
  away_to_delta         from Beta down to Delta, away from the submenu
  down_highlight_opens, right_open_ms, left_closes, escape_*_closes
                        what the keys open and close
Writes menu-survey.json and the run's log to DIR; prints the result.

It moves the pointer and takes the keyboard, so it runs only on CI's runner
(CI=true), where no one is at the machine, and needs accessibility trust.
"""
import argparse
import json
import os
import pathlib
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--output", type=pathlib.Path, required=True)
    args = parser.parse_args()
    if sys.platform != "darwin":
        sys.exit("AppKit's menus: macOS only")
    if os.environ.get("CI") != "true":
        sys.exit("it moves the pointer and takes the keyboard: CI's runner only (CI=true)")
    args.output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        tool = pathlib.Path(tmp) / "menu_survey"
        subprocess.run(["swiftc", "-O", str(HERE / "macos_menu_survey" / "menu_survey.swift"), "-o", str(tool)],
                       check=True)
        run = subprocess.run([str(tool), "drive", str(tool)], capture_output=True, text=True, timeout=600)
    (args.output / "menu-survey.log").write_text(run.stdout + run.stderr)
    result = next((line[len("RESULT "):] for line in run.stdout.splitlines() if line.startswith("RESULT ")), None)
    if result is None:
        print(run.stdout[-4000:])
        sys.exit(f"the survey didn't finish (exit {run.returncode})")
    result = json.loads(result)
    (args.output / "menu-survey.json").write_text(json.dumps(result, indent=1, sort_keys=True))
    print(json.dumps(result, indent=1, sort_keys=True))
    sys.exit(run.returncode)


if __name__ == "__main__":
    main()
