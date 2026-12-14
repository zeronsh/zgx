#!/usr/bin/env python3
"""The macOS job's crate tests (ci.yml's `macos`): two builds, the same tests.

They were 13 `cargo test` commands, each with packages and features of its
own. Cargo resolves features once per command, from the packages it names,
so each command built the crates they share again: in one job zgx-gpu
compiled 11 times, zgx, zgx-desktop and wgpu 8 times, and the steps spent
about 16 of the job's 20 minutes compiling and 4 testing (Dec 9).

Here the commands with default features build together in one `cargo test
--no-run`, and those with sound in another (GROUPS). Then each STEPS entry
runs the test binaries its command ran, with its arguments, as cargo runs
them: from the package's directory, with cargo's environment for it. A
group's union of packages can add features to a crate that one command
alone wouldn't have (a dev-dependency of another package): the tests run
with at least the features they had.

    python3 scripts/macos_tests.py [--video] [--only STEP...] [--list] [--no-run]

--video adds zgx-video's tests (the job installs ffmpeg first). Every step
runs; the script fails at the end if any failed, naming them. Doc tests stay
cargo's (`cargo test --workspace --doc`, a step of the job), and the steps'
doc tests with sound run here (`--doc` on the sound group's packages).
"""
from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import time

# Group -> (packages, features). Every package a step names is in its group.
GROUPS = {
    "default": (["zgx", "zgx-components", "zgx-desktop", "zgx-workload", "zgx-gpu", "zgx-fx", "zgx-audio",
                 "zgx-terminal", "zgx-script"], []),
    # zgx-run outside the default group: its default features turn on
    # zgx-desktop's `mimalloc`, which no default-group command had.
    "sound": (["zgx-audio", "zgx-desktop", "zgx-run"],
              ["zgx-audio/device", "zgx-audio/vorbis", "zgx-audio/mp3", "zgx-audio/opus", "zgx-audio/aac",
               "zgx-audio/hrtf", "zgx-desktop/audio", "zgx-run/audio-all"]),
}
VIDEO = "zgx-video"

# What `cargo test` runs with no target flags: the library's, the binaries'
# and the integration tests' harnesses (examples are built, not run: clippy
# --all-targets builds them on macOS).
ALL = ("lib", "bin", "test")


def step(name, group, packages, targets=ALL, args=(), tests=(), examples=(), expect=None):
    """`targets`: the kinds run ("lib", "bin", "test": every integration test);
    `tests`: integration tests by name, `examples`: examples run as tests
    (`--example`); `expect`: a line its output must have."""
    return {"name": name, "group": group, "packages": packages, "targets": targets, "args": list(args),
            "tests": tests, "examples": examples, "expect": expect}


CORE = ["zgx", "zgx-components", "zgx-desktop", "zgx-workload"]
STEPS = [
    # cargo test -p zgx -p zgx-components -p zgx-desktop -p zgx-workload --lib --bins --tests --example ...
    # (the examples with tests in them, not the ~180 others: test_ci_plan.py checks the list)
    step("core", "default", CORE, examples=("model", "component_workload", "kitchen_sink", "zeron", "zgx_monitor")),
    # ... --test macos_kvo_teardown -- --nocapture, its line checked
    step("kvo-teardown", "default", CORE, targets=(), tests=("macos_kvo_teardown",), args=["--nocapture"],
         expect="macos_kvo_teardown: KVO observer survives AccessKit teardown"),
    # ... --lib -- --test-threads=1 --ignored --exact <the system clipboard's round trips>
    step("clipboard", "default", CORE, targets=("lib",), args=[
        "--test-threads=1", "--ignored", "--exact",
        "clipboard::tests::html_and_its_text_round_trip_through_the_system_clipboard",
        "clipboard::tests::types_round_trip_through_the_system_clipboard",
        "clipboard::tests::an_image_with_its_text_and_types_round_trips_through_the_system_clipboard"]),
    # metal_frame::: the direct Metal path's shaders are their WGSL's
    # translation (polyline.metal went stale when draw.wgsl changed: no job
    # ran it, as d3d11_frame:: runs Direct3D 11's on Windows).
    step("gpu", "default", ["zgx-gpu"], targets=("lib",), tests=("text", "platform"),
         args=["text_scripts::", "editor_selection::", "patched_wgpu_hal::", "queue_rest_tests", "metal_frame::"]),
    step("fx", "default", ["zgx-fx"]),
    step("audio-reads", "default", ["zgx-audio"], targets=("lib",), args=["reads"]),
    step("terminal", "default", ["zgx-terminal"]),
    step("script-soak", "default", ["zgx-script"], targets=(), tests=("soak",)),
    step("script-state", "default", ["zgx-script"], targets=(), tests=("state",), args=[
        "--test-threads=1", "script::runaway", "script::a_script_short_of_its_budget",
        "script::garbage_from_builtins", "script::copies_of_state", "script::a_script_keeping_nodes"]),
    # cargo test -p zgx-audio --features device,vorbis,mp3,opus,aac,hrtf
    step("audio", "sound", ["zgx-audio"]),
    # cargo test -p zgx-desktop --features audio --lib -- audio::
    step("desktop-audio", "sound", ["zgx-desktop"], targets=("lib",), args=["audio::"]),
    # cargo test -p zgx-run --features audio-all
    step("run-audio", "sound", ["zgx-run"]),
    step("video", "default", [VIDEO]),
]


def cargo(*args: str) -> list[str]:
    return [os.environ.get("CARGO", "cargo"), *args, "--locked"]


def build(group: str, packages: list[str], features: list[str], steps: list[dict], metadata: dict) -> list[dict]:
    """The group's test binaries, built in one command: cargo's
    compiler-artifact and build-script-executed messages.

    Target flags apply to every package named, so the integration tests go by
    name (a step running all of a package's: each of them), and `--lib`
    builds every named package's unit tests, which only zgx-script's soak and
    state steps don't need: its library's harness is the one built for nothing."""
    by_name = {p["name"]: p for p in metadata["packages"]}
    wanted = [s for s in steps if s["group"] == group]
    flags = []
    if any("lib" in s["targets"] for s in wanted):
        flags.append(("--lib",))
    if any("bin" in s["targets"] for s in wanted):
        flags.append(("--bins",))
    for s in wanted:
        names = list(s["tests"])
        if "test" in s["targets"]:
            names += [t["name"] for p in s["packages"] for t in by_name[p]["targets"] if "test" in t["kind"]]
        flags += [("--test", t) for t in names] + [("--example", e) for e in s["examples"]]
    command = cargo("test", "--no-run", "--message-format=json-render-diagnostics",
                    *[f for p in packages for f in ("-p", p)],
                    *(["--features", ",".join(features)] if features else []),
                    *[f for flag in dict.fromkeys(flags) for f in flag])
    print(f"::group::build {group}: {' '.join(command)}", flush=True)
    started = time.monotonic()
    out = subprocess.run(command, stdout=subprocess.PIPE, text=True)
    print(f"::endgroup::\nbuilt {group} in {time.monotonic() - started:.0f} s", flush=True)
    if out.returncode:
        sys.exit(f"::error::cargo test --no-run ({group}) failed")
    return [json.loads(line) for line in out.stdout.splitlines() if line.startswith("{")]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--video", action="store_true")
    parser.add_argument("--only", nargs="*")
    parser.add_argument("--list", action="store_true")
    parser.add_argument("--no-run", action="store_true", help="build the binaries only")
    options = parser.parse_args()
    steps = [s for s in STEPS if (s["name"] != "video" or options.video)
             and (not options.only or s["name"] in options.only)]
    if options.list:
        for s in steps:
            print(s["name"], s["group"], " ".join(s["packages"]), " ".join(s["args"]))
        return 0

    metadata = json.loads(subprocess.run(cargo("metadata", "--format-version", "1", "--no-deps"),
                                         stdout=subprocess.PIPE, text=True, check=True).stdout)
    packages = {p["id"]: p for p in metadata["packages"]}
    target_dir = metadata["target_directory"]
    sysroot = subprocess.run(["rustc", "--print", "sysroot"], stdout=subprocess.PIPE, text=True,
                             check=True).stdout.strip()

    # Each group's binaries: (package name, kind, target name) -> executable.
    binaries: dict[tuple[str, str, str, str], tuple[str, str]] = {}
    out_dirs: dict[str, str] = {}
    for group, (names, features) in GROUPS.items():
        names = names + ([VIDEO] if group == "default" and any(s["name"] == "video" for s in steps) else [])
        if not any(s["group"] == group for s in steps):
            continue
        for message in build(group, names, features, steps, metadata):
            if message.get("reason") == "build-script-executed":
                out_dirs[message["package_id"]] = message["out_dir"]
            if message.get("reason") != "compiler-artifact" or not message.get("executable"):
                continue
            if not message["profile"]["test"]:
                continue  # a binary built for an integration test to run, not a harness
            pid = message["package_id"]
            if pid not in packages:
                continue
            kind = message["target"]["kind"][0]
            kind = {"cdylib": "lib", "rlib": "lib", "staticlib": "lib", "dylib": "lib"}.get(kind, kind)
            binaries[(group, packages[pid]["name"], kind, message["target"]["name"])] = (message["executable"], pid)

    if options.no_run:
        return 0
    failed = []
    library_path = os.pathsep.join([os.path.join(target_dir, "debug", "deps"), os.path.join(target_dir, "debug"),
                                    os.path.join(sysroot, "lib", "rustlib", "aarch64-apple-darwin", "lib"),
                                    os.path.join(sysroot, "lib")])
    for s in steps:
        runs = []
        for (group, name, kind, target), (exe, pid) in sorted(binaries.items()):
            if group != s["group"] or name not in s["packages"]:
                continue
            if kind in s["targets"] or (kind == "test" and target in s["tests"]) \
                    or (kind == "example" and target in s["examples"]):
                runs.append((exe, pid, f"{name} {kind} {target}"))
        missing = [t for t in s["tests"] if not any(f" test {t}" in r[2] for r in runs)] + \
                  [e for e in s["examples"] if not any(f" example {e}" in r[2] for r in runs)]
        if not runs or missing:
            failed.append(s["name"])
            print(f"::error::{s['name']}: no test binary built for {missing or s['packages']}", flush=True)
            continue
        print(f"::group::{s['name']}: {len(runs)} binaries", flush=True)
        output = []
        started = time.monotonic()
        for exe, pid, what in runs:
            package = packages[pid]
            env = dict(os.environ, CARGO_MANIFEST_DIR=os.path.dirname(package["manifest_path"]),
                       CARGO_PKG_NAME=package["name"], CARGO_PKG_VERSION=package["version"],
                       DYLD_FALLBACK_LIBRARY_PATH=os.pathsep.join(
                           p for p in [library_path, os.environ.get("DYLD_FALLBACK_LIBRARY_PATH", ""),
                                       os.path.expanduser("~/lib"), "/usr/local/lib", "/usr/lib"] if p))
            if pid in out_dirs:
                env["OUT_DIR"] = out_dirs[pid]
            print(f"     Running {what} ({os.path.relpath(exe)})", flush=True)
            if s["expect"]:
                run = subprocess.run([exe, *s["args"]], cwd=env["CARGO_MANIFEST_DIR"], env=env,
                                     stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
                print(run.stdout, end="", flush=True)
                output.append(run.stdout)
            else:
                run = subprocess.run([exe, *s["args"]], cwd=env["CARGO_MANIFEST_DIR"], env=env)
            if run.returncode:
                failed.append(f"{s['name']} ({what})")
        if s["expect"] and not any(s["expect"] in o for o in output):
            failed.append(f"{s['name']} (no line `{s['expect']}`)")
        print(f"::endgroup::\n{s['name']}: {time.monotonic() - started:.0f} s", flush=True)

    # The sound group's doc tests (its commands ran them; the job's
    # `cargo test --workspace --doc` runs everyone's with default features).
    if any(s["group"] == "sound" for s in steps):
        names, features = GROUPS["sound"]
        print("::group::doc tests with sound", flush=True)
        doc = subprocess.run(cargo("test", "--doc", *[f for p in names for f in ("-p", p)],
                                   "--features", ",".join(features)))
        print("::endgroup::", flush=True)
        if doc.returncode:
            failed.append("sound doc tests")
    if failed:
        print(f"::error::failed: {', '.join(failed)}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
