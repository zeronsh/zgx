#!/usr/bin/env python3
"""What a real input method does in zgx's entry and text view, beside
AppKit's NSTextField and NSTextView.

    cargo build -p zgx-desktop --example atspi_text
    python3 scripts/macos_ime_survey.py target/debug/examples/atspi_text --output DIR --on-ci

For the Japanese IME (romaji typing) and Pinyin, both shipped with macOS,
opens AppKit's fields (scripts/macos_ime_survey/ime_reference.swift) and
then zgx's `atspi_text` example, and in each field types from the same
caret (scripts/macos_ime_survey/ime_survey.swift): Japanese にほんご, moved
through, converted, its candidates listed and moved in, committed with
Return, then かな cancelled with Escape; Pinyin nihao, 1 taking the first
candidate, then nihao cancelled. After each key: the field's value and
selection (the marked text is in the value as it shows), the input
method's windows on screen (its candidates) and each place it asked the
app for (`firstRectForCharacterRange:`, which the reference's text views
and zgx's window, under `ZGX_PRESENT_LOG`, write to stderr). Prints, step
by step, where zgx and AppKit differ, positions relative to where the
composition starts. Writes DIR/<ime>-<app>.json.

Windows show and take focus and the keys go through the system as a
keyboard's do, so this runs on CI's macOS runner (`--on-ci`, where CI=true)
or a Mac idle 20 minutes. Needs Accessibility permission (exits 2 without).
"""
import argparse
import json
import os
import pathlib
import shutil
import signal
import subprocess
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
TOOLS = HERE / "macos_ime_survey"


def idle_minutes():
    out = subprocess.run(["ioreg", "-c", "IOHIDSystem"], capture_output=True, text=True).stdout
    for line in out.splitlines():
        if "HIDIdleTime" in line:
            return int(line.split()[-1]) / 1e9 / 60
    return 0.


def build(out):
    tools = {}
    for name in ("ime_survey", "ime_reference"):
        binary = out / name
        subprocess.run(["swiftc", "-O", str(TOOLS / f"{name}.swift"), "-o", str(binary)], check=True)
        tools[name] = binary
    return tools


PLIST = """<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>{name}</string>
<key>CFBundleIdentifier</key><string>dev.zgx.ime-survey.{name}</string>
<key>CFBundleName</key><string>{name}</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
"""


def bundle(binary, out, name):
    """`binary` as an app (`name.app`), for LaunchServices to start."""
    app = out / f"{name}.app"
    (app / "Contents" / "MacOS").mkdir(parents=True, exist_ok=True)
    shutil.copy2(binary, app / "Contents" / "MacOS" / name)
    (app / "Contents" / "Info.plist").write_text(PLIST.format(name=name))
    return app


def survey(app, args, ime, tool, out, label, env=()):
    """The survey of `app` (a bundle), started as a user's apps are: through
    LaunchServices (`open`), in the login session, where the input methods'
    servers are; an app this script started itself reaches none of them
    (`IMKCFRunLoopWakeUpReliable`), its keys typed as they are."""
    log = out / f"{ime}-{label}.stderr"
    log.write_text("")
    executable = app / "Contents" / "MacOS" / app.stem
    command = ["open", "-n", "--stdout", "/dev/null", "--stderr", str(log)]
    for pair in env:
        command += ["--env", pair]
    subprocess.run([*command, str(app), "--args", *args], check=True)
    pid = None
    for _ in range(50):
        found = subprocess.run(["pgrep", "-f", str(executable)], capture_output=True, text=True).stdout.split()
        if found:
            pid = int(found[-1])
            break
        time.sleep(0.2)
    if pid is None:
        return dict(error=f"{app} didn't start")
    try:
        time.sleep(3)
        run = subprocess.run([str(tool), str(pid), ime, str(log)], capture_output=True, text=True, timeout=600)
        if run.returncode == 3:
            sys.exit(2)
        if run.returncode != 0:
            return dict(error=f"ime_survey exited {run.returncode}: {run.stderr[-2000:]}")
        report = json.loads(run.stdout)
        (out / f"{ime}-{label}.json").write_text(json.dumps(report, indent=1, ensure_ascii=False))
        return report
    finally:
        try:
            os.kill(pid, signal.SIGTERM)
            time.sleep(1)
            os.kill(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass


def relative(rect, start):
    """`rect` from the composition's start (the box of the character there,
    which AppKit's `firstRectForCharacterRange:` gives too: an empty
    range's AX box in an NSTextView is a line above it): left from left,
    top from top."""
    if not rect or not start:
        return None
    return [round(rect[0] - start[0]), round(rect[1] - start[1]), round(rect[2]), round(rect[3])]


def client_counts(lines):
    """Each question asked (`CLIENT` lines) and how many times, in order;
    where an invalidate came from beside it."""
    counts = {}
    for line in lines:
        name = line.split(" ")[0]
        if name == "invalidate":
            name = line
        counts[name] = counts.get(name, 0) + 1
    return counts


def describe(step, start, value_before):
    value = step.get("value", "")
    shown = value
    # The text the step left in place of the original's, around the caret.
    if value_before is not None:
        a = 0
        while a < min(len(value), len(value_before)) and value[a] == value_before[a]:
            a += 1
        b = 0
        while (b < min(len(value), len(value_before)) - a
               and value[len(value) - 1 - b] == value_before[len(value_before) - 1 - b]):
            b += 1
        shown = f"@{a} {value[a:len(value) - b]!r}"
    windows = [(w["owner"], relative(w["rect"], start)) for w in step.get("ime windows", [])]
    asked = [(tuple(a["asked"]), relative(a["rect"], start)) for a in step.get("asked", [])]
    # Each distinct question once, the last answer to it.
    seen = {}
    for question, answer in asked:
        seen[question] = answer
    return (f"shows {shown} sel {step.get('selection')} "
            f"candidates {windows} asked {[(list(q), a) for q, a in seen.items()]}\n"
            f"      sent {step.get('calls')}\n"
            f"      client {client_counts(step.get('client', []))}")


def compare(reports):
    for ime, apps in reports.items():
        print(f"\n######## {ime}")
        for app, report in apps.items():
            if "error" in report:
                print(f"{app}: {report['error']}")
            else:
                print(f"{app}: source {report.get('source before')} -> "
                      f"{[f.get('source') for f in report.get('fields', [])]}")
        names = ["Survey entry", "Survey text view"]
        for name in names:
            print(f"\n===== {name}")
            fields = {app: next((f for f in r.get("fields", []) if f.get("field") == name), {})
                      for app, r in apps.items()}
            for app, f in fields.items():
                print(f"   {app}: start {f.get('composition start')} box {f.get('start box')} "
                      f"char {f.get('start character box')} warm up {f.get('warm up')}")
            steps = max((len(f.get("steps", [])) for f in fields.values()), default=0)
            for i in range(steps):
                label = next((f["steps"][i]["step"] for f in fields.values() if len(f.get("steps", [])) > i), "?")
                print(f"-- {label}")
                for app, f in fields.items():
                    if len(f.get("steps", [])) <= i:
                        continue
                    print(f"   {app}: {describe(f['steps'][i], f.get('start character box'), f.get('value before'))}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("zgx", type=pathlib.Path, help="the atspi_text example")
    parser.add_argument("--output", type=pathlib.Path, required=True)
    parser.add_argument("--ime", action="append", choices=["japanese", "chinese"])
    parser.add_argument("--on-ci", action="store_true", help="on CI's macOS runner: no idle check")
    args = parser.parse_args()
    if args.on_ci and os.environ.get("CI") != "true":
        sys.exit("--on-ci is for CI's runner (CI=true)")
    if not args.on_ci and idle_minutes() < 20:
        sys.exit("the Mac hasn't been idle 20 minutes: windows would take a user's focus")
    out = args.output
    out.mkdir(parents=True, exist_ok=True)
    tools = build(out)
    appkit = bundle(tools["ime_reference"], out, "ime_reference")
    zgx = bundle(args.zgx, out, "atspi_text")
    # The input methods' own apps, started as the system starts them when a
    # user picks one, before an app asks for them: on a fresh runner the
    # first app to type otherwise reaches none (IMKCFRunLoopWakeUpReliable).
    for app in ("JapaneseIM-RomajiTyping", "SCIM"):
        subprocess.run(["open", "-g", f"/System/Library/Input Methods/{app}.app"], check=False)
    time.sleep(5)
    running = subprocess.run(["pgrep", "-lf", "Input Methods"], capture_output=True, text=True).stdout
    print(f"input methods running:\n{running}")
    reports = {}
    for ime in args.ime or ["japanese", "chinese"]:
        reports[ime] = {
            "appkit": survey(appkit, ["300"], ime, tools["ime_survey"], out, "appkit"),
            "zgx": survey(zgx, ["--smoke-test"], ime, tools["ime_survey"], out, "zgx",
                          env=["ZGX_PRESENT_LOG=1"]),
        }
    compare(reports)


if __name__ == "__main__":
    main()
