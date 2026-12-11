#!/usr/bin/env python3
"""Which of ci.yml's jobs a change needs, and the runners they will take.

Run by the `plan` job of .github/workflows/ci.yml. It lists the changed
files (a pull request's from the API; a push's from the compare of `before`
and `after`) and gives each one the jobs it can affect, by the first rule in
RULES that matches it. A file no rule matches runs every job, as does a
change it cannot list (too many files, the API failing, a manual run): when
unsure, everything runs.

  - Docs, the site, the changelog and other workflows run nothing; the
    Markdown that tests read (doctests, the reference) runs those tests' jobs.
  - Code compiled for one platform alone (cfg(windows) modules, the Metal
    and Direct3D backends, the vendored platform crates) runs that
    platform's jobs.
  - A workspace package's files run the jobs that compile it (CRATE_JOBS,
    from the manifests: the jobs building the whole workspace, and those
    building a part of it that depends on the package); its tests, the jobs
    that run them (TEST_JOBS), never perf. The Odin bindings run linux-odin
    and linux-wasm, and each script the jobs that run it.
  - Anything else (vendor/, Cargo.*, CI itself, a file no rule knows) runs
    every job.

perf (about 70 minutes, and 42% of the runner time when it ran on every pull
request push) counts the instructions of headless scenes built from the
crates on Linux. On a pull request it runs when the change touches what those
scenes run (the packages its scenes build, vendor/, Cargo.*, scripts/perf;
not tests, docs or one platform's code), or with the `ci:perf` label (add
it, then re-run). On main it runs with every run that tests anything. (The
binaries pull requests measure against come from perf-base.yml:
gate_base.py.)

perf counts on xeon, a self-hosted runner, while the repository variable
ZGX_PERF_XEON is 1 and xeon is up and not too busy (perf_runner): one job, perf-xeon,
in place of the hosted perf-main and perf-rest. A run counts base and head on
the one machine it gets, and the table names it.

Outputs, to $GITHUB_OUTPUT:

  jobs         JSON object, each of ci.yml's jobs (SUITE_JOBS) -> true/false
  reservation  "linux=N windows=N macos=N": a runner for each job, and one Linux
               runner for the `CI result` job. The admit job carries it in its
               name, where every run in the queue (zgx's and zeron's) reads it.
  pr           the pull request's number (pull requests only), for the admit job name
  admit        "true" when some job runs and admission is on (CI_ADMISSION):
               else the admit job is skipped, its runner's queue with it
"""

from __future__ import annotations

import calendar
import json
import os
import re
import sys
import time
import urllib.error
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import linux_image  # noqa: E402

# Suite -> its jobs in ci.yml and the runner each takes (its runs-on), in the
# shape zeron's plan.py has, which test_ci_admit.py reads. A suite's jobs run
# side by side: Linux as one job took 45 minutes of steps one after another.
SUITE_JOBS = {
    "linux": [("linux-lint", "linux"), ("linux-test", "linux"), ("linux-wasm", "linux"),
              ("linux-gpu", "linux"), ("linux-probes", "linux"), ("linux-odin", "linux")],
    "perf": [("perf-main", "linux"), ("perf-rest", "linux"), ("perf-xeon", "xeon"), ("perf", "linux")],
    "macos": [("macos", "macos"), ("macos-metal", "macos")],
    "windows": [("windows", "windows"), ("windows-d3d11", "windows")],
}
# Job -> the runner it takes.
JOBS = {job: runner for jobs in SUITE_JOBS.values() for job, runner in jobs}
# A planned job run as steps of another of ci.yml's jobs, on its runner: the
# plan selects each as before, and the job runs the steps of those selected.
# macOS's runners are few and zeron's too: one a run, not two.
FOLDED = {"macos-metal": "macos"}

# perf's builds count their scenes side by side, and `perf` merges their
# tables into one verdict: the planner selects `perf`, and its parts follow.
PERF_PARTS = ("perf-main", "perf-rest")
# Or, on xeon (a self-hosted runner, 32 threads: perf_runner), all of it in one job.
PERF_XEON = "perf-xeon"
ALL = tuple(job for job in JOBS if job not in PERF_PARTS + (PERF_XEON,))
LINUX = tuple(job for job, _ in SUITE_JOBS["linux"])
MACOS = tuple(job for job, _ in SUITE_JOBS["macos"])
WINDOWS = tuple(job for job, _ in SUITE_JOBS["windows"])
PLATFORMS = LINUX + MACOS + WINDOWS
# The jobs that build the whole workspace, every target (clippy --workspace
# --all-targets, cargo test --workspace --doc): any crate's change is theirs.
WORKSPACE = ("linux-lint", "linux-test", "macos", "windows")
NOTHING = ()
PERF_LABEL = "ci:perf"

WORKFLOW = ".github/workflows/ci.yml"

# Built only for Windows: cfg(windows) modules and Windows-only vendored code.
WINDOWS_ONLY = [
    "vendor/accesskit_windows/**",
    "vendor/winit/src/platform_impl/windows/**",
    "vendor/winit/src/platform/windows.rs",
    "vendor/wgpu-hal/src/dx12/**",
    "crates/zgx-desktop/src/*/win32.rs",
    "crates/zgx-gpu/src/dx12_fill.rs",
    "crates/zgx-gpu/src/dxgi.rs",
    "crates/zgx-gpu/src/dxgi_present.rs",
    "crates/zgx-gpu/src/fxc_child.rs",
    "crates/zgx-gpu/src/d3d11_frame.rs",
    "crates/zgx-gpu/src/*.hlsl",
    "crates/zgx-gpu/src/dxbc/**",
    "crates/zgx-script/src/file_events_windows.rs",
    "scripts/d3d11_shaders.py",
]
# Built only for macOS.
MACOS_ONLY = [
    "vendor/accesskit_macos/**",
    "vendor/winit/src/platform_impl/macos/**",
    "vendor/winit/src/platform/macos.rs",
    "vendor/wgpu-hal/src/metal/**",
    "crates/zgx-desktop/src/native_host/macos.rs",
    "crates/zgx-gpu/src/metal_frame.rs",
    "crates/zgx-text/src/core_text_glyphs.rs",
    "crates/zgx-gpu/src/*.metal",
    "crates/zgx-script/src/file_events.rs",
    "scripts/macos_*",
    "scripts/macos_*/**",
    "scripts/*.swift",
]
# Built only for Linux: its windowing, accessibility and desktop services,
# which perf's headless scenes never run (but do link: gate_base.py).
LINUX_ONLY = [
    "vendor/accesskit_unix/**",
    "vendor/accesskit_atspi_common/**",
    "vendor/winit/src/platform_impl/linux/**",
    "vendor/winit/src/platform/x11.rs",
    "vendor/winit/src/platform/wayland.rs",
    "crates/zgx-desktop/src/linux_*.rs",
    "crates/zgx-desktop/src/x11_*.rs",
    "crates/zgx-desktop/src/wayland_*.rs",
    "crates/zgx-desktop/src/*/x11.rs",
    "crates/zgx-desktop/src/*/wayland.rs",
    "crates/zgx-desktop/src/*/linux.rs",
    "crates/zgx-desktop/src/native_host/gtk.rs",
    "crates/zgx-desktop/src/native_host/webkitgtk.rs",
    "crates/zgx-desktop/src/portal_parent/**",
    "crates/zgx-script/src/file_events_linux.rs",
]

# The jobs that build only part of the workspace -> the packages and exact
# Cargo features they build: ("dev", package, features) builds tests/examples
# too (its dev-dependencies with it), ("lib", package, features) builds the
# package alone. `"all"` enables every feature of that package (`--all-features`).
# With feature-resolved transitive dependencies, `crate_jobs` computes the
# exact set of packages each job actually compiles (never walking disabled
# optional dependencies).
PART_JOBS = {
    "linux-wasm": [
        ("dev", "zgx-dom", ("audio-effects", "audio-vorbis", "audio-mp3", "audio-opus", "audio-streams")),
        ("dev", "zgx-audio", ("vorbis", "mp3", "opus", "hrtf")),
        # C and Odin apps' library for the browser.
        ("lib", "zgx-c", ()),
    ],
    "linux-gpu": [("dev", "zgx-gpu", ()), ("dev", "zgx-3d", ("gltf",)), ("dev", "zgx-video", ())],
    "linux-probes": [
        ("dev", "zgx-desktop", ("terminal", "webkitgtk")),
        ("lib", "zgx-run", ()),
        ("lib", "zgx-script", ("all",)),
    ],
    "linux-odin": [("lib", "zgx-c", ())],
    "macos-metal": [("dev", "zgx-gpu", ()), ("dev", "zgx-desktop", ())],
    "windows-d3d11": [("dev", "zgx-gpu", ("d3d11",))],
    # Its scenes are these packages' examples; the inlining check reads
    # zgx-fx, which zgx-gpu inlines from.
    "perf": [
        ("dev", "zgx-desktop", ()), ("dev", "zgx-script", ()), ("dev", "zgx-c", ()), ("dev", "zgx", ()),
        ("dev", "zgx-terminal", ()), ("dev", "zgx-3d", ()), ("dev", "zgx-video", ()), ("lib", "zgx-fx", ()),
    ],
}

# A workspace package's directory -> the jobs that compile it: the WORKSPACE
# jobs and the PART_JOBS that reach it. Made by `crate_jobs` from `cargo
# metadata`; test_ci_plan.py checks it is still what the manifests say
# (`python3 .github/ci/plan.py --crates` prints it anew).
CRATE_JOBS = {
    "comparisons/demo": WORKSPACE,
    "comparisons/workload": WORKSPACE + ("linux-gpu", "linux-probes", "perf", "macos-metal"),
    "crates/zgx": ALL,
    "crates/zgx-3d": WORKSPACE + ("linux-gpu", "linux-probes", "perf"),
    "crates/zgx-audio": WORKSPACE + ("linux-wasm", "linux-probes", "linux-odin", "perf"),
    "crates/zgx-c": WORKSPACE + ("linux-wasm", "linux-odin", "perf"),
    "crates/zgx-components": WORKSPACE + ("linux-wasm", "linux-gpu", "linux-probes", "linux-odin", "perf", "macos-metal"),
    "crates/zgx-desktop": WORKSPACE + ("linux-gpu", "linux-probes", "linux-odin", "perf", "macos-metal"),
    "crates/zgx-decode": WORKSPACE + ("linux-wasm", "linux-gpu", "linux-probes", "linux-odin", "perf", "macos-metal", "windows-d3d11"),
    "crates/zgx-dom": WORKSPACE + ("linux-wasm",),
    "crates/zgx-fx": WORKSPACE + ("linux-wasm", "linux-gpu", "linux-odin", "perf", "macos-metal", "windows-d3d11"),
    "crates/zgx-ghostty-sys": WORKSPACE,
    "crates/zgx-gpu": WORKSPACE + ("linux-gpu", "linux-probes", "linux-odin", "perf", "macos-metal", "windows-d3d11"),
    "crates/zgx-ladybird-sys": WORKSPACE,
    "crates/zgx-module": WORKSPACE + ("linux-gpu", "linux-probes", "linux-odin", "perf", "macos-metal"),
    "crates/zgx-module/fixture": WORKSPACE + ("perf",),
    "crates/zgx-module/fixture-typed": WORKSPACE + ("perf",),
    "crates/zgx-module/macros": WORKSPACE + ("perf",),
    "crates/zgx-run": WORKSPACE + ("linux-gpu", "linux-probes", "perf", "macos-metal"),
    "crates/zgx-script": WORKSPACE + ("linux-wasm", "linux-gpu", "linux-probes", "linux-odin", "perf", "macos-metal"),
    "crates/zgx-terminal": WORKSPACE + ("linux-probes", "linux-odin", "perf"),
    "crates/zgx-text": WORKSPACE + ("linux-gpu", "linux-probes", "linux-odin", "perf", "macos-metal", "windows-d3d11"),
    "crates/zgx-video": WORKSPACE + ("linux-gpu", "perf"),
    "scripts/perf/fingerprint": WORKSPACE + ("linux-gpu", "linux-probes", "perf", "macos-metal"),
}
# A package's tests -> the jobs that run them, beside the WORKSPACE jobs
# (which build every package's tests). perf's scenes are examples, not tests.
TEST_JOBS = {
    "crates/zgx-gpu": ("linux-gpu", "macos-metal", "windows-d3d11"),
    "crates/zgx-3d": ("linux-gpu",),
    "crates/zgx-video": ("linux-gpu",),
    "crates/zgx-dom": ("linux-wasm",),
    "crates/zgx-audio": ("linux-wasm",),
}

# (jobs, patterns): a file takes the jobs of the first rule it matches; then
# a package's own files take CRATE_JOBS (its tests TEST_JOBS); no match, ALL.
RULES: list[tuple[tuple[str, ...], list[str]]] = [
    # The workflow itself defines every job: a change to it is tried in full,
    # unless the plan can read which jobs it changed (workflow_jobs,
    # action_jobs: main's `overrides`).
    (ALL, [WORKFLOW, ".github/actions/**"]),
    # perf's base binaries (which commit's stand in for the base), and the
    # comment its report posts: perf.
    (("perf",), [".github/ci/gate_base.py", ".github/ci/pr_comment.py"]),
    # The Linux image (its Mesa, fonts and Chrome): what Chrome parity's
    # guard draws on, in linux-gpu (`parity`).
    (("linux-gpu",), [".github/ci/linux-image/**"]),
    # The planner, admission and the cache prune decide what runs, not what
    # passes: their unit tests run in the plan job on every run (and in
    # linux-lint, against the workspace), and every run exercises plan, admit
    # and CI result. The cache Worker is deployed by hand. No test job.
    (NOTHING, [".github/ci/**"]),
    # Nothing this workflow builds, tests or reads.
    (NOTHING, [
        "site/**", "website/**", "changelog.d/**", "CHANGELOG.md", "LICENSE", ".gitignore", ".zed/**",
        ".github/workflows/site.yml", ".github/workflows/changelog.yml", ".github/workflows/release.yml",
        ".github/workflows/d3d12-debug-layer.yml", ".github/workflows/ci-caches.yml",
        ".github/workflows/d3d11-dxbc.yml",
        ".github/workflows/perf-base.yml",
        ".github/workflows/perf-image.yml",
        ".github/workflows/xeon.yml",
        ".github/workflows/ci-rerun.yml",
        "docs/results/**", "docs/platform-validation/**", "docs/performance/**", "scripts/**/*.md",
        # Comparisons outside the workspace and the fuzz crate: no job builds them.
        "comparisons/gpui/**", "comparisons/gpui-fast/**", "comparisons/gpui-fast-micro/**",
        "comparisons/quickgui/**", "comparisons/mygo/**", "comparisons/rune/**", "fuzz/**",
    ]),
    # Markdown compiled as doctests (`#[doc = include_str!]`): `cargo test
    # --doc` runs on Linux and macOS, and `cargo doc` denies its warnings.
    (("linux-lint", "linux-test", "macos"), ["README.md", "docs/3d.md", "docs/composition.md", "docs/i18n.md",
                                            "docs/styling.md", "docs/window-controls.md"]),
    # Also read by zgx-script's reference tests (Linux, and Windows' reference_docs::).
    (("linux-lint", "linux-test", "macos", "windows"), ["docs/getting-started.md"]),
    (("linux-lint", "linux-test", "windows"), ["docs/reference/**"]),
    # zgx-script's ui test compares components.png.
    (("linux-test",), ["docs/images/**"]),
    (WINDOWS, WINDOWS_ONLY),
    (MACOS, MACOS_ONLY),
    # The Linux desktop's code: every Linux job building zgx-desktop.
    (("linux-lint", "linux-test", "linux-gpu", "linux-probes", "linux-odin"), LINUX_ONLY),
    # The Linux jobs' packages and Vulkan loader; perf installs with apt-install.sh too.
    (LINUX, [".github/linux-packages.txt", "scripts/build_vulkan_loader.sh", "scripts/fetch_release.sh"]),
    (LINUX + ("perf",), [".github/apt-install.sh"]),
    # Luau formatting.
    (("linux-lint",), ["stylua.toml", ".styluaignore"]),
    # The Odin bindings: tested in linux-odin, built for a page in
    # linux-wasm.
    (("linux-odin", "linux-wasm"), ["bindings/**"]),
]
# What Chrome parity's scenes draw and lay out with, and its guard: a change
# to one runs the guard, a step of linux-gpu (the `parity` output), when
# linux-gpu runs. The image pins Chrome's version; vendor/ holds wgpu and the
# text stack. A ci.yml change runs it where it runs linux-gpu (`parity`).
PARITY = [
    "crates/zgx/**", "crates/zgx-gpu/**", "crates/zgx-decode/**", "crates/zgx-text/**", "vendor/**", "Cargo.lock",
    "scripts/parity/**", ".github/ci/linux-image/**",
]

# Scripts, after the packages (scripts/perf/fingerprint is one).
SCRIPT_RULES: list[tuple[tuple[str, ...], list[str]]] = [
    # Chrome parity's harness and guard: linux-gpu runs the guard (`parity`).
    (("linux-gpu",), ["scripts/parity/**"]),
    # The gate and the inlining check, and their tests (linux-lint).
    (("linux-lint", "perf"), ["scripts/perf/**"]),
    # The checks linux-lint runs, and the scripts' own tests.
    (("linux-lint",), ["scripts/check_forks.py", "scripts/check_release_lists.py", "scripts/test_*.py"]),
    (("linux-lint", "macos"), ["scripts/unpatched_check.sh"]),
    # What the macOS jobs run besides scripts/macos_* (macos_native_validation.py
    # runs the component host's smoke; test_ci_plan.py checks every script a
    # job names, and those they name, is that job's).
    (("linux-probes", "macos-metal"), ["scripts/component_host_smoke.py"]),
    (("linux-probes", "windows"), ["scripts/windows_webview_smoke.py"]),
    (LINUX + ("windows",), ["scripts/windows_input.py", "scripts/windows_guard.py", "scripts/trust_servers.py"]),
    # The native probes: Linux's (linux-lint tests their list's core counts).
    (("linux-lint", "linux-probes"), ["scripts/linux_smokes.py", "scripts/platform_smoke.py"]),
    # An Odin app in a page, in headless Chrome: linux-wasm runs it.
    (("linux-wasm",), ["scripts/odin_web_smoke.py", "scripts/odin_web_exports.py"]),
    (("linux-probes",), ["scripts/*_smoke.py"]),
    # The Odin package's install check and its tools: linux-odin runs them.
    (("linux-odin",), ["scripts/odin_*.sh"]),
    # Any other script the Linux jobs may run.
    (LINUX, ["scripts/**"]),
    # Markdown nothing compiles (Markdown inside a crate's sources or
    # templates may be include_str!'d: code, after the packages).
    (NOTHING, ["docs/**", "*.md", "vendor/**/*.md", "comparisons/**/*.md"]),
]


def crate_jobs(metadata: dict, root: str) -> dict[str, tuple[str, ...]]:
    """CRATE_JOBS as `cargo metadata --no-deps` (`metadata`, of the workspace at
    `root`) has it, following only enabled dependencies and features."""
    packages = {p["name"]: p for p in metadata["packages"]}

    def on_target(dep: dict, wasm: bool) -> bool:
        # A dependency for one side of wasm32 only (`[target.'cfg(target_arch
        # = "wasm32")'.dependencies]` or `cfg(not(…))`'s) is built by the
        # jobs on that side alone: the browser's job, linux-wasm, the one on
        # wasm32's.
        target = dep.get("target")
        if target == 'cfg(target_arch = "wasm32")':
            return wasm
        if target == 'cfg(not(target_arch = "wasm32"))':
            return not wasm
        return True

    def enabled_closure(roots, wasm: bool):
        visited: set[str] = set()
        enabled: dict[str, set[str]] = {}
        pending_weak: dict[str, set[str]] = {}
        queue: list[tuple[str, str | None, bool]] = []

        def enable_feature(pkg_name: str, feat: str) -> None:
            feats = enabled.setdefault(pkg_name, set())
            if feat in packages[pkg_name]["features"] and feat not in feats:
                feats.add(feat)
                queue.append((pkg_name, feat, False))

        def add_pkg(name: str, default_feats: bool = True, extra: tuple[str, ...] = (), dev: bool = False) -> None:
            if name not in packages:
                return
            newly_visited = name not in visited
            if newly_visited:
                visited.add(name)
                enabled.setdefault(name, set())
                queue.append((name, None, False))
                for weak_feat in pending_weak.pop(name, ()):
                    enable_feature(name, weak_feat)
            if default_feats:
                enable_feature(name, "default")
            if "all" in extra:
                for f in packages[name]["features"]:
                    enable_feature(name, f)
            else:
                for f in extra:
                    enable_feature(name, f)
            if dev:
                queue.append((name, "__DEV__", True))

        for how, name, extra in roots:
            add_pkg(name, True, extra, dev=(how == "dev"))

        while queue:
            pkg_name, feat, is_dev = queue.pop()
            pkg = packages[pkg_name]
            if is_dev:
                for d in (d for d in pkg["dependencies"] if on_target(d, wasm)):
                    if d.get("kind") == "dev" and not d.get("optional"):
                        add_pkg(d["name"], d.get("uses_default_features", True), tuple(d.get("features", ())))
                continue
            if feat is None:
                for d in (d for d in pkg["dependencies"] if on_target(d, wasm)):
                    if d.get("kind") in (None, "build") and not d.get("optional"):
                        add_pkg(d["name"], d.get("uses_default_features", True), tuple(d.get("features", ())))
                continue
            for item in pkg["features"].get(feat, ()):
                if item.startswith("dep:"):
                    dep_key = item[4:]
                    for d in (d for d in pkg["dependencies"] if on_target(d, wasm)):
                        if (d.get("rename") or d["name"]) == dep_key and d.get("kind") in (None, "build"):
                            add_pkg(d["name"], d.get("uses_default_features", True), tuple(d.get("features", ())))
                elif "/" in item:
                    dep_key, sub_feat = item.split("/", 1)
                    weak = dep_key.endswith("?")
                    dep_key = dep_key.rstrip("?")
                    for d in (d for d in pkg["dependencies"] if on_target(d, wasm)):
                        if (d.get("rename") or d["name"]) == dep_key and d.get("kind") in (None, "build"):
                            if weak and d.get("optional") and d["name"] not in visited:
                                pending_weak.setdefault(d["name"], set()).add(sub_feat)
                            else:
                                add_pkg(
                                    d["name"],
                                    d.get("uses_default_features", True),
                                    tuple(d.get("features", ())) + (sub_feat,),
                                )
                else:
                    if item in pkg["features"]:
                        enable_feature(pkg_name, item)
                    for d in (d for d in pkg["dependencies"] if on_target(d, wasm)):
                        if (d.get("rename") or d["name"]) == item and d.get("kind") in (None, "build") and d.get("optional"):
                            add_pkg(d["name"], d.get("uses_default_features", True), tuple(d.get("features", ())))
        return visited

    reach = {job: enabled_closure(roots, job == "linux-wasm") for job, roots in PART_JOBS.items()}
    out = {}
    for name, package in packages.items():
        directory = os.path.relpath(os.path.dirname(package["manifest_path"]), root).replace(os.sep, "/")
        out[directory] = tuple(job for job in ALL if job in WORKSPACE or name in reach.get(job, ()))
    return dict(sorted(out.items()))


def _glob(pattern: str) -> re.Pattern:
    out, i = "", 0
    while i < len(pattern):
        if pattern.startswith("**/", i):
            out, i = out + "(?:.*/)?", i + 3
        elif pattern.startswith("**", i):
            out, i = out + ".*", i + 2
        elif pattern[i] == "*":
            out, i = out + "[^/]*", i + 1
        elif pattern[i] == "?":
            out, i = out + "[^/]", i + 1
        else:
            out, i = out + re.escape(pattern[i]), i + 1
    return re.compile(out + r"\Z")


_COMPILED = [(jobs, [_glob(p) for p in patterns]) for jobs, patterns in RULES]
_PARITY = [_glob(p) for p in PARITY]
_SCRIPTS = [(jobs, [_glob(p) for p in patterns]) for jobs, patterns in SCRIPT_RULES]
_LINUX_ONLY = [_glob(p) for p in LINUX_ONLY]
# Deepest first: crates/zgx-module/fixture before crates/zgx-module.
_PACKAGES = sorted(CRATE_JOBS, key=len, reverse=True)
_CRATE_README = _glob("crates/*/README.md")


def jobs_for(path: str) -> tuple[str, ...]:
    """The jobs a change to `path` can affect."""
    for jobs, patterns in _COMPILED:
        if any(p.match(path) for p in patterns):
            return jobs
    if _CRATE_README.match(path):
        return NOTHING  # a crate's README, which nothing compiles
    for package in _PACKAGES:
        if path.startswith(package + "/"):
            if path.startswith(package + "/tests/"):
                own = TEST_JOBS.get(package, ())
                return tuple(job for job in ALL if job in WORKSPACE or job in own)
            return CRATE_JOBS[package]
    for jobs, patterns in _SCRIPTS:
        if any(p.match(path) for p in patterns):
            return jobs
    return ALL


def perf_builds(path: str) -> bool:
    """Whether `path` can change perf's binaries or what they run: what perf
    measures, and the Linux-only code linked in beside it. Binaries built from
    two commits differing in nothing like this are the same (gate_base.py)."""
    return "perf" in jobs_for(path) or any(p.match(path) for p in _LINUX_ONLY)


def workflow_parts(text: str) -> dict[str, str] | None:
    """ci.yml's text as its parts: "" (all before its jobs) and each job's
    lines, from its key to the next job's (comments between jobs go with the
    job above them). None when it has no `jobs:`."""
    head, found, body = text.partition("\njobs:\n")
    if not found:
        return None
    parts = {"": head}
    keys = list(re.finditer(r"^  ([\w-]+):[ \t]*$", body, re.M))
    if keys and body[:keys[0].start()].strip():
        parts[""] += body[:keys[0].start()]
    for i, key in enumerate(keys):
        end = keys[i + 1].start() if i + 1 < len(keys) else len(body)
        parts[key.group(1)] = body[key.start():end]
    return parts


def workflow_jobs(old: str, new: str) -> tuple[str, ...]:
    """The jobs a change of ci.yml from `old` to `new` can affect: those whose
    own lines changed (perf's parts as perf). Anything else changed (its
    triggers, its env, plan, admit, the result job, a job added or gone that
    is no planned job): every job."""
    before, after = workflow_parts(old), workflow_parts(new)
    if before is None or after is None:
        return ALL
    changed = {part for part in before.keys() | after.keys() if before.get(part) != after.get(part)}
    jobs: set[str] = set()
    for part in changed:
        if part not in JOBS:
            return ALL
        jobs.add("perf" if part in PERF_PARTS + (PERF_XEON,) else part)
        jobs.update(job for job, host in FOLDED.items() if host == part)
    return tuple(job for job in ALL if job in jobs)


def action_jobs(workflow: str, path: str) -> tuple[str, ...]:
    """The jobs a change to `path`, a file of one of .github/actions, can
    affect: those of ci.yml (`workflow`) that use that action (perf's parts as
    perf). Used by none, or by plan, admit or the result job: every job."""
    action = re.match(r"\.github/actions/([^/]+)/", path)
    parts = workflow_parts(workflow)
    if not action or parts is None:
        return ALL
    uses = re.compile(rf"^\s*(?:- )?uses: \./\.github/actions/{re.escape(action.group(1))}[ \t]*$", re.M)
    users = {part for part, text in parts.items() if uses.search(text)}
    if not users or any(part not in JOBS for part in users):
        return ALL
    return tuple(job for job in ALL
                 if job in users or FOLDED.get(job) in users
                 or (job == "perf" and users & set(PERF_PARTS + (PERF_XEON,))))


def select(paths: list[str] | None, event: str, labels: set[str] = frozenset(),
           overrides: dict[str, tuple[str, ...]] | None = None) -> tuple[dict[str, bool], dict[str, str]]:
    """Job -> whether it runs, and job -> why (the first file that needs it).
    `overrides`: a path's jobs where the plan read them closer than jobs_for
    can (ci.yml's changed jobs, an action's users)."""
    overrides = overrides or {}
    if paths is None:
        return {job: True for job in JOBS}, {job: "changed files unknown: everything runs" for job in JOBS}
    jobs = {job: False for job in JOBS}
    why: dict[str, str] = {}
    for path in paths:
        for job in overrides.get(path, jobs_for(path)):
            if not jobs[job]:
                jobs[job], why[job] = True, f"`{path}`"
    if event == "pull_request":
        if PERF_LABEL in labels and not jobs["perf"]:
            jobs["perf"], why["perf"] = True, f"label `{PERF_LABEL}`"
    elif any(jobs.values()) and not jobs["perf"]:
        # main: every tested commit gets measured, and keeps its binaries for pull requests.
        jobs["perf"], why["perf"] = True, "main: with every run"
    for part in PERF_PARTS:
        jobs[part] = jobs["perf"]
        if jobs[part]:
            why[part] = why["perf"]
    jobs[PERF_XEON] = False
    return jobs, why


def parity(paths: list[str] | None, event: str, ref: str, jobs: dict[str, bool]) -> tuple[bool, str]:
    """Whether linux-gpu runs Chrome parity's guard, and why: on every main
    push it runs on, else when what the scenes draw with changed (PARITY), the
    workflow changed where it selects linux-gpu, or the files are unknown."""
    if not jobs["linux-gpu"]:
        return False, "linux-gpu doesn't run"
    if paths is None:
        return True, "changed files unknown"
    if event == "push" and ref == "refs/heads/main":
        return True, "main: with every linux-gpu run"
    for path in paths:
        if path == WORKFLOW or any(p.match(path) for p in _PARITY):
            return True, f"`{path}`"
    return False, "nothing its scenes draw with changed"


# xeon --------------------------------------------------------------------------------------------
#
# xeon is a self-hosted runner (zeronsh/zgx's alone; jobs in a fresh rootless
# container, off the LAN). perf takes it when the repository variable
# ZGX_PERF_XEON is 1, the code is this repository's own, and xeon is up and
# not too busy; otherwise the hosted runners, as before. GitHub has no fallback of its
# own: a job asking for a runner that is down waits a day. xeon.yml's
# heartbeat, run on xeon every 15 minutes, says it is up without an
# Administration token (listing runners needs one; reading jobs doesn't).

XEON_LABEL = "xeon"
XEON_ALIVE = 45 * 60  # a heartbeat started this recently: xeon is up
XEON_LATE = 10 * 60  # a job queued on xeon this long, none running: xeon is down, whatever the heartbeat said
# perf jobs already waiting for xeon past which the next takes the hosted
# runners. One waits out the job before it there (about 25 minutes); on the
# hosted runners perf is two jobs of about 40 minutes, in a pool of 20 the
# whole organization shares, and when it is busy (a burst of pushes) they
# wait as long for it first, and hold back every other job after.
XEON_PERF_WAITING = 2


def perf_runner(enabled: bool, own: bool, jobs: list[dict], now: float) -> tuple[bool, str]:
    """Whether perf runs on xeon, and why (or why not).

    `jobs`: recent jobs that asked for xeon (`xeon_jobs`), with `name`,
    `status`, `created` and `started` (epoch seconds, None when not)."""
    if not enabled:
        return False, "hosted: the ZGX_PERF_XEON variable isn't 1"
    if not own:
        return False, "hosted: a fork's pull request never runs on xeon"
    # Queued behind a job running there is a queue, not xeon down.
    running = any(j["status"] == "in_progress" for j in jobs)
    late = [j for j in jobs if j["status"] == "queued" and now - j["created"] > XEON_LATE]
    if late and not running:
        return False, f"hosted: xeon left `{late[0]['name']}` queued {int((now - late[0]['created']) // 60)} min"
    # A job running there is xeon up: the heartbeat waits behind it.
    started = [j["started"] for j in jobs if j["started"]]
    if not running and (not started or now - max(started) > XEON_ALIVE):
        return False, f"hosted: no job started on xeon in the last {XEON_ALIVE // 60} min (heartbeat)"
    waiting = sum(j["status"] == "queued" and j["name"] == PERF_XEON for j in jobs)
    if waiting >= XEON_PERF_WAITING:
        return False, f"hosted: xeon has {waiting} perf jobs waiting already"
    return True, "xeon"


def use_xeon(jobs: dict[str, bool], why: dict[str, str], reason: str) -> None:
    """perf's parts become one job on xeon."""
    if not jobs["perf"]:
        return
    for part in PERF_PARTS:
        jobs[part] = False
        why.pop(part, None)
    jobs[PERF_XEON], why[PERF_XEON] = True, f"{why['perf']}; {reason}"


# The Linux jobs take the xeon-linux runners (four instances on xeon, each a
# job at a time, in the CI image: .github/ci/linux-image) when the variable
# ZGX_LINUX_XEON is 1, the code is this repository's own, the image of this
# tree's tag is built (main builds it: linux-image.yml), and the runners are
# up and not already behind; otherwise the hosted runners, as before. There
# they wait for nothing in GitHub's queue, at a share of xeon that yields to
# perf and to Wing (systemd weights): slower a job, but never queued an hour.
XEON_LINUX_LABEL = "xeon-linux"
# Batch branches (~/sol-tools/zgx-batch): their Linux jobs wait for xeon-linux.
BATCH_PREFIX = "batch/"
XEON_LINUX_BEHIND = 6  # Linux jobs already waiting for xeon-linux: past this, hosted


def linux_runner(enabled: bool, own: bool, image: bool | None, jobs: list[dict], now: float,
                 waits: str = "") -> tuple[bool, str]:
    """Whether the Linux jobs run on xeon-linux, and why (or why not).

    `image`: whether ghcr has the CI image of this tree's tag (None: couldn't
    tell). `jobs`: recent jobs that asked for xeon-linux, as perf_runner's.
    `waits`: why this run waits its turn there rather than go hosted, behind
    or not (as long as xeon-linux is up): a push to main, whose jobs there
    write xeon's warm caches (its job-end hook, zgx-xeon-cache; Dec 10: gpu,
    wasm and probes never written in a day while main's pushes went hosted),
    or a batch (~/sol-tools/zgx-batch: one run landing many pull requests,
    whose Linux jobs waited two hours in the hosted queue with xeon idle)."""
    if not enabled:
        return False, "hosted: the ZGX_LINUX_XEON variable isn't 1"
    if not own:
        return False, "hosted: a fork's pull request never runs on xeon"
    if image is None:
        return False, "hosted: couldn't tell whether the CI image of this tree is built"
    if not image:
        return False, "hosted: the CI image of this tree isn't built (main builds it: linux-image.yml)"
    late = [j for j in jobs if j["status"] == "queued" and now - j["created"] > XEON_LATE]
    started = [j["started"] for j in jobs if j["started"]]
    if waits and started and now - max(started) <= XEON_ALIVE:
        return True, f"xeon-linux: {waits}"
    if late:
        return False, f"hosted: xeon-linux left `{late[0]['name']}` queued {int((now - late[0]['created']) // 60)} min"
    if not started or now - max(started) > XEON_ALIVE:
        return False, f"hosted: no job started on xeon-linux in the last {XEON_ALIVE // 60} min (heartbeat)"
    waiting = sum(1 for j in jobs if j["status"] == "queued")
    if waiting >= XEON_LINUX_BEHIND:
        return False, f"hosted: {waiting} jobs wait for xeon-linux already"
    return True, "xeon-linux"


# Under a backlog the queue linux_runner reads is blind: it reads the last few
# runs of ci.yml, and with dozens queued those are pushes not yet planned, so
# xeon-linux looks idle to every run and its four runners would take the Linux
# jobs of all of them (six a run, Dec 9: 57 runs queued). Then one run in
# XEON_LINUX_SHARE takes xeon-linux, about what four runners clear beside the
# hosted pool's twenty, and the rest stay hosted.
XEON_BACKLOG_RUNS = 10  # runs of ci.yml queued at once: a backlog
XEON_LINUX_SHARE = 4


def backlog_share(queued: int | None, run: int) -> tuple[bool, str]:
    """Whether run number `run` may take xeon-linux with `queued` runs of ci.yml queued (None: couldn't tell)."""
    if queued is None:
        return False, "hosted: couldn't count the runs queued"
    if queued >= XEON_BACKLOG_RUNS and run % XEON_LINUX_SHARE:
        return False, f"hosted: {queued} runs queued, and xeon-linux takes one run in {XEON_LINUX_SHARE} then"
    return True, "xeon-linux"


def queued_runs(repo: str) -> int:
    return api(f"/repos/{repo}/actions/workflows/ci.yml/runs?status=queued&per_page=1")["total_count"]


def epoch(timestamp: str | None) -> float | None:
    return calendar.timegm(time.strptime(timestamp, "%Y-%m-%dT%H:%M:%SZ")) if timestamp else None


def xeon_jobs(repo: str, labels: tuple[str, ...] = (XEON_LABEL,)) -> dict[str, list[dict]]:
    """Jobs that asked for each of `labels` in the last few runs of ci.yml and xeon.yml."""
    found: dict[str, list[dict]] = {label: [] for label in labels}
    for workflow, runs in (("ci.yml", 10), ("xeon.yml", 3)):
        try:
            listed = api(f"/repos/{repo}/actions/workflows/{workflow}/runs?per_page={runs}")["workflow_runs"]
        except urllib.error.HTTPError as error:
            if error.code != 404:
                raise
            continue  # not on the default branch yet (a pull request adding it): none of its runs
        for run in listed:
            for job in api(f"/repos/{repo}/actions/runs/{run['id']}/jobs?per_page=100")["jobs"]:
                # A skipped job never reached xeon: no sign it is up.
                for label in labels:
                    if label in (job.get("labels") or []) and job.get("conclusion") != "skipped":
                        found[label].append({"name": job["name"], "status": job["status"],
                                             "created": epoch(job.get("created_at")),
                                             "started": epoch(job.get("started_at"))})
    return found


def suites_of(jobs: dict[str, bool]) -> tuple[dict[str, bool], dict[str, list[str]]]:
    """The suites a job selection runs, and the jobs each leaves out (jobs_to_run's arguments)."""
    suites = {suite: any(jobs[job] for job, _ in members) for suite, members in SUITE_JOBS.items()}
    skip = {suite: [job for job, _ in members if not jobs[job]] for suite, members in SUITE_JOBS.items()}
    return suites, skip


def jobs_to_run(suites: dict[str, bool], skip: dict[str, list[str]] | None = None) -> dict[str, list[tuple[str, str]]]:
    skip = skip or {}
    return {suite: [job for job in SUITE_JOBS[suite] if job[0] not in skip.get(suite, ())]
            for suite, enabled in suites.items() if enabled}


def job_flags(running: dict[str, list[tuple[str, str]]]) -> dict[str, bool]:
    """Each of ci.yml's jobs -> whether it runs (the plan's `jobs` output)."""
    chosen = {job for jobs in running.values() for job, _ in jobs}
    return {job: job in chosen for job in JOBS}


# The hosted runner the Linux jobs take off xeon (ci.yml's runs-on before xeon).
HOSTED_LINUX = "ubuntu-26.04"


def on_xeon_linux(running: dict[str, list[tuple[str, str]]]) -> dict[str, list[tuple[str, str]]]:
    """The Linux jobs on xeon-linux: none of them takes a hosted runner."""
    return {suite: [(job, XEON_LINUX_LABEL if job in LINUX else runner) for job, runner in jobs]
            for suite, jobs in running.items()}


def admitting(jobs: dict[str, bool], setting: str | None) -> bool:
    """Whether the admit job runs: some job does, and admission is on.

    Off (CI_ADMISSION, as admit.py reads it), it would only start the run, a
    hosted runner's queue (up to 42 minutes, Dec 8) on every run's path for
    nothing: skipped, the jobs start once the plan ends."""
    return any(jobs.values()) and (setting or "on").lower() not in ("off", "false", "0")


def reservation(running: dict[str, list[tuple[str, str]]], event: str = "", ref: str = "") -> dict[str, int]:
    counts = {"linux": 1, "windows": 0, "macos": 0}  # 1: the `CI result` job
    # A runner a job of ci.yml: those folded into another, one with it.
    for job, runner in {(FOLDED.get(job, job), runner) for jobs in running.values() for job, runner in jobs}:
        if runner in counts:  # not xeon: no hosted runner
            counts[runner] += 1
    return counts


def format_reservation(counts: dict[str, int]) -> str:
    return " ".join(f"{k}={counts[k]}" for k in ("linux", "windows", "macos"))


# GitHub API --------------------------------------------------------------------------------------

def api(path: str):
    url = os.environ.get("GITHUB_API_URL", "https://api.github.com") + path
    request = urllib.request.Request(url, headers={
        "Authorization": f"Bearer {os.environ['GITHUB_TOKEN']}",
        "Accept": "application/vnd.github+json",
        "X-GitHub-Api-Version": "2022-11-28",
    })
    with urllib.request.urlopen(request, timeout=30) as response:
        return json.load(response)


def pull_request_files(repo: str, number: int, expected: int) -> list[str] | None:
    files: list[dict] = []
    page = 1
    while True:
        batch = api(f"/repos/{repo}/pulls/{number}/files?per_page=100&page={page}")
        files.extend(batch)
        if len(batch) < 100:
            break
        page += 1
    # The API lists at most 3000 files: run everything rather than guess.
    return paths_of(files) if len(files) >= expected else None


# A push to main that main has moved past -------------------------------------------------------
#
# Under load a main run can wait an hour for runners while further pushes
# land; each of them runs too, on a tree that holds this one's changes. So a
# job a later push's run selects as well is left to it: it tests this commit's
# changes there, on newer code. What only this commit's run does still runs:
# perf, which measures this commit against its parent (a later run measures
# against its own), and any job no later push selects. Its caches are
# written by the later run (perf-base.yml keeps each commit's binaries apart).

SKIP_MARKERS = ("[skip ci]", "[ci skip]", "[no ci]", "[skip actions]", "[actions skip]", "skip-checks: true")


def later_pushes(repo: str, after: str, head: str) -> list[str] | None:
    """The files main's commits after `after` (up to `head`) change, or None
    when they can't stand in for it: not strictly ahead of it (a force push),
    too many files to list, or a commit whose message skips CI (its run never
    comes)."""
    compare = api(f"/repos/{repo}/compare/{after}...{head}")
    if compare.get("status") != "ahead" or compare.get("files") is None or len(compare["files"]) >= 300:
        return None
    for commit in compare.get("commits", []):
        message = (commit.get("commit") or {}).get("message", "").lower()
        if any(marker in message for marker in SKIP_MARKERS):
            return None
    return paths_of(compare["files"])


def leave_to_later(jobs: dict[str, bool], why: dict[str, str], later: list[str], head: str) -> list[str]:
    """Each job a later push selects too, off (perf and its parts stay: this
    commit's own measurement). Returns the jobs left."""
    selected, _ = select(later, "push")
    left = []
    for job, on in jobs.items():
        if on and selected[job] and job != "perf" and job not in PERF_PARTS:
            jobs[job] = False
            why[job] = f"main moved on to {head[:9]}, whose run tests it"
            left.append(job)
    return left


def compare_files(repo: str, base: str, head: str) -> list[str] | None:
    if not base or set(base) == {"0"}:
        return None  # a new branch: nothing to compare with
    files = api(f"/repos/{repo}/compare/{base}...{head}").get("files")
    # compare lists at most 300 files.
    if files is None or len(files) >= 300:
        return None
    return paths_of(files)


def paths_of(files: list[dict]) -> list[str]:
    """Each file's path, and a renamed file's old path too (it left that place)."""
    paths = []
    for f in files:
        paths.append(f["filename"])
        if f.get("previous_filename"):
            paths.append(f["previous_filename"])
    return paths


def workflow_overrides(repo: str, event: str, payload: dict, paths: list[str]) -> dict[str, tuple[str, ...]]:
    """ci.yml's and the actions' changed files -> the jobs they change (main's
    `overrides`): the workflow as this run has it against its base's. Not
    readable: none (jobs_for's every job)."""
    base = (payload.get("pull_request", {}).get("base", {}).get("sha") if event == "pull_request"
            else payload.get("before") if event == "push" else None)
    here = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), WORKFLOW)
    try:
        with open(here, encoding="utf-8") as f:
            new = f.read()
        overrides = {path: action_jobs(new, path) for path in paths if path.startswith(".github/actions/")}
        if WORKFLOW in paths and base and base.strip("0"):
            import base64
            old = base64.b64decode(api(f"/repos/{repo}/contents/{WORKFLOW}?ref={base}")["content"]).decode()
            overrides[WORKFLOW] = workflow_jobs(old, new)
        return overrides
    except (OSError, KeyError, ValueError) as error:
        print(f"::warning::could not read which jobs the workflow's change touches ({error}); running every job")
        return {}


def main() -> int:
    if sys.argv[1:] == ["--crates"]:
        import subprocess
        root = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
        metadata = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--no-deps", "--offline"],
                                             cwd=root, capture_output=True, text=True, check=True).stdout)
        for directory, jobs in crate_jobs(metadata, root).items():
            print(f"    {directory!r}: {jobs},")
        return 0
    event = os.environ["GITHUB_EVENT_NAME"]
    repo = os.environ["GITHUB_REPOSITORY"]
    with open(os.environ["GITHUB_EVENT_PATH"]) as f:
        payload = json.load(f)

    paths: list[str] | None = None
    labels: set[str] = set()
    try:
        if event == "pull_request":
            # The pull request as it is now, not as in the event: labels added before a re-run count.
            pr = api(f"/repos/{repo}/pulls/{payload['pull_request']['number']}")
            labels = {label["name"] for label in pr.get("labels", [])}
            paths = pull_request_files(repo, pr["number"], pr.get("changed_files", 0))
        elif event == "push":
            paths = compare_files(repo, payload.get("before", ""), payload.get("after", ""))
        # workflow_dispatch and anything else: everything.
    except (OSError, KeyError, ValueError) as error:  # URLError, HTTPError, timeouts, bad JSON
        print(f"::warning::could not list the changed files ({error}); running every job")
        paths = None

    overrides = {}
    if paths is not None and any(path == WORKFLOW or path.startswith(".github/actions/") for path in paths):
        overrides = workflow_overrides(repo, event, payload, paths)
    jobs, why = select(paths, event, labels, overrides)
    if event == "push" and payload.get("ref") == "refs/heads/main" and paths is not None:
        try:
            head = api(f"/repos/{repo}/branches/main")["commit"]["sha"]
            after = payload.get("after", "")
            later = later_pushes(repo, after, head) if head != after else None
            if later is not None:
                leave_to_later(jobs, why, later, head)
        except (OSError, KeyError, ValueError) as error:
            print(f"::warning::could not tell whether main moved on ({error}); running what this push needs")
    own = event != "pull_request" or payload["pull_request"]["head"]["repo"]["full_name"] == repo
    perf_on = jobs["perf"] and os.environ.get("ZGX_PERF_XEON") == "1"
    linux = any(jobs[job] for job in LINUX)
    linux_on = linux and os.environ.get("ZGX_LINUX_XEON") == "1"
    seen: dict[str, list[dict]] = {XEON_LABEL: [], XEON_LINUX_LABEL: []}
    read_error = None
    if own and (perf_on or linux_on):
        try:
            seen = xeon_jobs(repo, (XEON_LABEL, XEON_LINUX_LABEL))
        except (OSError, KeyError, ValueError) as error:
            read_error = error
    if jobs["perf"]:
        if read_error is not None:
            on, reason = False, f"hosted: couldn't read xeon's jobs ({read_error})"
        else:
            on, reason = perf_runner(os.environ.get("ZGX_PERF_XEON") == "1", own, seen[XEON_LABEL], time.time())
        if on:
            use_xeon(jobs, why, reason)
        else:
            why["perf"] = f"{why['perf']}; {reason}"
    image_ref = ""
    linux_xeon = False
    head_ref = (payload.get("pull_request") or {}).get("head", {}).get("ref", "")
    waits = ("main's push writes its warm caches" if event == "push" and payload.get("ref") == "refs/heads/main"
             else "a batch lands many pull requests" if event == "pull_request" and own
             and head_ref.startswith(BATCH_PREFIX) else "")
    if linux:
        image = None
        if linux_on and own and read_error is None:
            try:
                image_ref = linux_image.ref()
                image = linux_image.exists(linux_image.tag(), os.environ["GITHUB_TOKEN"])
            except (OSError, KeyError, ValueError):
                image = None
        if read_error is not None and linux_on and own:
            linux_xeon, reason = False, f"hosted: couldn't read xeon's jobs ({read_error})"
        else:
            linux_xeon, reason = linux_runner(linux_on, own, image, seen[XEON_LINUX_LABEL], time.time(), waits=waits)
        if linux_xeon and not waits:
            try:
                queued = queued_runs(repo)
            except (OSError, KeyError, ValueError):
                queued = None
            linux_xeon, reason = backlog_share(queued, int(os.environ.get("GITHUB_RUN_NUMBER", "0")))
        for job in LINUX:
            if jobs[job]:
                why[job] = f"{why[job]}; {reason}"
    guard, guard_why = parity(paths, event, payload.get("ref", ""), jobs)
    running = jobs_to_run(*suites_of(jobs))
    if linux_xeon:
        running = on_xeon_linux(running)
    counts = reservation(running)
    out = {
        "jobs": json.dumps(job_flags(running), separators=(",", ":")),
        "reservation": format_reservation(counts),
        # The Linux jobs' runner, image ('' on a hosted runner: no container)
        # and cache keys' prefix (xeon's caches are its own: actions/cache
        # keeps paths relative to the workspace, which a container moves).
        "linux_runner": XEON_LINUX_LABEL if linux_xeon else HOSTED_LINUX,
        "linux_image": image_ref if linux_xeon else "",
        "linux_cache": "xeon-" if linux_xeon else "",
        "pr": str(payload["pull_request"]["number"]) if event == "pull_request" else "",
        "admit": "true" if admitting(jobs, os.environ.get("CI_ADMISSION")) else "false",
        # linux-gpu's Chrome parity guard (scripts/parity/guard.py): a step, not a job.
        "parity": "true" if guard else "false",
    }
    with open(os.environ["GITHUB_OUTPUT"], "a") as f:
        for key, value in out.items():
            f.write(f"{key}={value}\n")

    lines = ["### CI plan", "", f"Changed files: {'unknown' if paths is None else len(paths)}", "",
             "| job | runs | because of |", "|---|---|---|"]
    for job, on in jobs.items():
        lines.append(f"| {job} | {'yes' if on else '–'} | {why.get(job, 'not affected')} |")
    lines += ["", f"Chrome parity guard (in linux-gpu): {'yes' if guard else 'no'}, {guard_why}"]
    lines += ["", f"Reserved runners: `{out['reservation']}`"]
    if event == "pull_request" and not jobs["perf"]:
        lines += ["", f"perf runs on pull requests that change what it measures. Add the `{PERF_LABEL}` "
                  "label and re-run to measure this one anyway."]
    text = "\n".join(lines)
    print(text)
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a") as f:
            f.write(text + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
