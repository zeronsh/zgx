"""plan.py's rules and the jobs it selects, and admit.py being zeron's."""

import hashlib
import json
import pathlib
import re
import subprocess
import sys
import unittest
import urllib.error

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))

import plan  # noqa: E402

NONE = ()
ALL = plan.ALL
# What a package every job builds runs: all but the Odin package's macOS
# check, which its own files alone run.
BUILT = tuple(job for job in ALL if job != "macos-package")


LINUX, MACOS, WINDOWS, WORKSPACE = plan.LINUX, plan.MACOS, plan.WINDOWS, plan.WORKSPACE
CORE = tuple(j for j in ALL if j != "perf")
PERF = ("perf",) + plan.PERF_PARTS


class RuleTests(unittest.TestCase):
    def test_no_crate_compiles_its_readme(self):
        """crates/*/README.md runs nothing (plan.py's _CRATE_README): true while
        no source includes one (the root README, zgx-desktop's docs, is not)."""
        include = re.compile(r'include(?:_str|_bytes)?!\(\s*"([^"]+)"\s*\)')
        for source in (ROOT / "crates").rglob("*.rs"):
            if "target" in source.parts:
                continue
            for named in include.findall(source.read_text(encoding="utf-8", errors="replace")):
                path = (source.parent / named).resolve()
                if path.name == "README.md" and path.parent.parent == ROOT / "crates":
                    self.fail(f"{source.relative_to(ROOT)} includes {path.relative_to(ROOT)}: "
                              "plan.py's crate-README rule would skip its jobs")

    def check(self, cases):
        for path, jobs in cases:
            self.assertEqual(set(plan.jobs_for(path)), set(jobs), path)

    def test_nothing(self):
        self.check([
            ("site/index.html", NONE), ("website/package.json", NONE), ("CHANGELOG.md", NONE),
            ("changelog.d/1234.md", NONE), ("docs/layout.md", NONE), ("docs/results/x/report.json", NONE),
            ("docs/platform-validation/linux/run.log", NONE), ("AGENTS.md", NONE), ("CLAUDE.md", NONE),
            ("crates/zgx-gpu/README.md", NONE), ("vendor/winit/ZGX_PATCH.md", NONE),
            ("scripts/perf/README.md", NONE), (".github/workflows/release.yml", NONE),
            (".github/workflows/site.yml", NONE), (".github/workflows/ci-caches.yml", NONE),
            (".github/workflows/perf-base.yml", NONE), (".github/workflows/perf-image.yml", NONE),
            (".github/workflows/xeon.yml", NONE),
            (".github/ci/cache-worker/worker.js", NONE),
            ("comparisons/gpui/src/main.rs", NONE), ("fuzz/fuzz_targets/parse.rs", NONE),
        ])

    def test_markdown_the_tests_read(self):
        self.check([
            ("README.md", ("linux-lint", "linux-test", "macos")),
            ("docs/styling.md", ("linux-lint", "linux-test", "macos")),
            ("docs/3d.md", ("linux-lint", "linux-test", "macos")),
            ("docs/getting-started.md", ("linux-lint", "linux-test", "macos", "windows")),
            ("docs/reference/state.md", ("linux-lint", "linux-test", "windows")),
            ("docs/images/components.png", ("linux-test",)),
            # Markdown inside a crate's sources or templates may be compiled in (scaffold.rs).
            ("crates/zgx-script/templates/common/README.md", plan.CRATE_JOBS["crates/zgx-script"]),
        ])

    def test_one_platform(self):
        self.check([
            ("crates/zgx-desktop/src/popup_window/win32.rs", WINDOWS),
            ("crates/zgx-gpu/src/dx12_fill.rs", WINDOWS),
            ("crates/zgx-gpu/src/draw.hlsl", WINDOWS),
            ("crates/zgx-gpu/src/dxbc/draw_vs.dxbc", WINDOWS),
            ("vendor/winit/src/platform_impl/windows/window.rs", WINDOWS),
            ("vendor/accesskit_windows/src/node.rs", WINDOWS),
            ("crates/zgx-gpu/src/metal_frame.rs", MACOS),
            ("crates/zgx-gpu/src/draw.metal", MACOS),
            ("crates/zgx-desktop/src/native_host/macos.rs", MACOS),
            ("vendor/winit/src/platform_impl/macos/view.rs", MACOS),
            ("scripts/macos_native_validation.py", MACOS),
            ("scripts/framepace.swift", MACOS),
            # Linux's desktop: not zgx-dom's wasm32 job.
            ("crates/zgx-desktop/src/x11_startup.rs", ("linux-lint", "linux-test", "linux-gpu", "linux-probes",
                                                       "linux-odin")),
            ("crates/zgx-desktop/src/popup_window/wayland.rs", ("linux-lint", "linux-test", "linux-gpu",
                                                                "linux-probes", "linux-odin")),
            ("vendor/accesskit_unix/src/lib.rs", ("linux-lint", "linux-test", "linux-gpu", "linux-probes",
                                                  "linux-odin")),
            (".github/linux-packages.txt", LINUX),
            (".github/apt-install.sh", LINUX + ("perf",)),
        ])

    def test_scripts(self):
        self.check([
            ("scripts/linux_smokes.py", ("linux-lint", "linux-probes")),
            ("scripts/wayland_ime_smoke.py", ("linux-probes",)),
            ("scripts/component_host_smoke.py", ("linux-probes", "macos-metal")),
            ("scripts/windows_webview_smoke.py", ("linux-probes", "windows")),
            ("scripts/macos_accessibility_probe.py", MACOS),
            ("scripts/macos_ax_tree.swift", MACOS),
            ("scripts/check_forks.py", ("linux-lint",)),
            ("scripts/test_semver_verdict.py", ("linux-lint",)),
            ("scripts/unpatched_check.sh", ("linux-lint", "macos")),
            ("scripts/perf/gate.py", ("linux-lint", "perf")),
            ("scripts/parity/guard.py", ("linux-gpu",)),
            ("scripts/parity/run.py", ("linux-gpu",)),
            ("scripts/fetch_release.sh", LINUX + ("macos-package",)),
            ("scripts/something_new.py", LINUX),
            ("stylua.toml", ("linux-lint",)),
        ])

    def test_every_script_a_job_runs_is_its(self):
        """A script ci.yml runs in a job, the scripts it runs (names), and all
        they import, take that job: a change to one is tried where it runs."""
        text = (ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")
        for job, lines in plan.workflow_parts(text).items():
            if job not in plan.JOBS or job in plan.PERF_PARTS + (plan.PERF_XEON, "perf"):
                continue
            code = "\n".join(line for line in lines.splitlines() if not line.lstrip().startswith("#"))
            # (script, run): a script run follows what it names and imports; one imported, its imports.
            todo = [(script, True) for script in re.findall(r"scripts/[\w./-]+\.(?:py|sh|swift)", code)]
            seen = set()
            while todo:
                script, run = todo.pop()
                if (script, run) in seen or not (ROOT / script).is_file():
                    continue
                seen.add((script, run))
                # A job's lines hold the steps of those folded into it too.
                ran_by = {job, *(f for f, host in plan.FOLDED.items() if host == job)}
                self.assertTrue(ran_by & set(plan.jobs_for(script)), f"{job} runs {script}")
                source = (ROOT / script).read_text(errors="replace")
                folder = str(pathlib.PurePosixPath(script).parent)
                todo += [(f"{folder}/{m}.py", False) for m in re.findall(r"^\s*(?:from|import) (\w+)", source, re.M)]
                if run:
                    todo += [(s, True) for s in re.findall(r"scripts/[\w./-]+\.(?:py|sh|swift)", source)]
                    todo += [(f"scripts/{m}", True) for m in re.findall(r"['\"/]([\w-]+\.(?:py|sh|swift))['\"]", source)]

    def test_odin_bindings(self):
        self.check([("bindings/odin/zgx.odin", ("linux-odin",)), ("bindings/odin/tests/a.odin", ("linux-odin",))])

    def test_the_odin_package_is_checked_on_macos_only_as_it_changes(self):
        # What opm installs, the archive it brings and the app built against
        # it: macOS's install check too. Nothing else takes a Mac for it.
        package = ("linux-odin", "macos-package")
        self.check([
            ("bindings/odin/zgx/zgx.odin", package),
            ("bindings/odin/zgx/odin.toml", package),
            ("bindings/odin/build.sh", package),
            ("bindings/odin/examples/counter/main.odin", package),
            ("scripts/odin_package_check.sh", package),
            ("scripts/odin_tools.sh", package),
            ("bindings/odin/examples/notes/main.odin", ("linux-odin",)),
            ("crates/zgx-c/src/lib.rs", WORKSPACE + ("linux-odin", "perf")),
        ])
        self.assertNotIn("macos-package", plan.jobs_for("crates/zgx/src/layout.rs"))

    def test_tests_skip_perf(self):
        self.check([
            ("crates/zgx/tests/overlays.rs", WORKSPACE),
            ("crates/zgx-script/tests/state.rs", WORKSPACE),
            ("crates/zgx-gpu/tests/d3d11_parity.rs", WORKSPACE + ("linux-gpu", "macos-metal", "windows-d3d11")),
            ("crates/zgx-dom/tests/luau.rs", WORKSPACE + ("linux-wasm",)),
            ("comparisons/demo/src/main.rs", WORKSPACE),
        ])

    def test_packages_take_the_jobs_that_build_them(self):
        self.check([
            # Every job compiles zgx and its renderer.
            # (The Odin package's macOS check aside: its files alone run it.)
            ("crates/zgx/src/layout.rs", BUILT), ("crates/zgx-gpu/build.rs", BUILT),
            # Luau and the script host: not Direct3D 11's zgx-gpu tests.
            ("crates/zgx-script/src/windows.rs", tuple(j for j in BUILT if j != "windows-d3d11")),
            # The browser's: no GPU, desktop, Odin or perf job.
            ("crates/zgx-dom/src/lib.rs", WORKSPACE + ("linux-wasm",)),
            # zgx-c: Odin's and perf's (micro_c_bench).
            ("crates/zgx-c/src/lib.rs", WORKSPACE + ("linux-odin", "perf")),
            ("crates/zgx-module/fixture/src/lib.rs", WORKSPACE + ("perf",)),
            ("crates/zgx-desktop/examples/heavy_headless.rs", plan.CRATE_JOBS["crates/zgx-desktop"]),
            ("comparisons/workload/src/lib.rs", plan.CRATE_JOBS["comparisons/workload"]),
            ("scripts/perf/fingerprint/src/lib.rs", plan.CRATE_JOBS["scripts/perf/fingerprint"]),
        ])
        self.assertIn("perf", plan.jobs_for("crates/zgx-desktop/examples/heavy_headless.rs"))
        self.assertNotIn("linux-wasm", plan.jobs_for("crates/zgx-desktop/src/lib.rs"))

    def test_disabled_optional_dependencies_do_not_trigger_unrelated_jobs(self):
        # Optional crates that a job does not enable via features should not
        # trigger that job (e.g. zgx-audio does not trigger macos-metal/linux-gpu;
        # zgx-c depends on it, so linux-odin and perf's micro_c_bench do).
        for job in ("linux-gpu", "macos-metal"):
            self.assertNotIn(job, plan.jobs_for("crates/zgx-audio/src/lib.rs"), job)
        for job in ("linux-wasm", "linux-odin", "macos-metal"):
            self.assertNotIn(job, plan.jobs_for("crates/zgx-3d/src/lib.rs"), job)
        # zgx-c's terminal embed depends on zgx-terminal: linux-odin runs.
        for job in ("linux-gpu", "macos-metal"):
            self.assertNotIn(job, plan.jobs_for("crates/zgx-terminal/src/lib.rs"), job)
        for job in ("linux-gpu", "linux-probes", "linux-odin", "macos-metal", "perf"):
            self.assertNotIn(job, plan.jobs_for("crates/zgx-ghostty-sys/src/lib.rs"), job)

    def test_every_example_with_tests_is_listed_in_ci(self):
        """Replacing `--all-targets` with explicit `--example` flags in linux-test
        and macos must never silently skip an example that contains `#[test]`."""
        try:
            listed = subprocess.run(["cargo", "metadata", "--format-version", "1", "--no-deps", "--offline"],
                                    cwd=ROOT, capture_output=True, text=True, timeout=120)
        except (OSError, subprocess.TimeoutExpired):
            self.skipTest("no cargo")
        if listed.returncode != 0:
            self.skipTest("no full checkout")
        meta = json.loads(listed.stdout)
        ci = (ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")
        # Map every non-feature-gated example in the packages tested by linux-test/macos.
        tested_pkgs = {"zgx", "zgx-components", "zgx-desktop", "zgx-workload", "zgx-script"}
        examples_with_tests: set[str] = set()
        for pkg in meta["packages"]:
            if pkg["name"] not in tested_pkgs:
                continue
            pkg_dir = pathlib.Path(pkg["manifest_path"]).parent
            ex_dir = pkg_dir / "examples"
            if not ex_dir.is_dir():
                continue
            # Collect files containing #[test] inside examples/.
            test_files = [p for p in ex_dir.rglob("*.rs") if "#[test]" in p.read_text(encoding="utf-8", errors="replace")]
            if not test_files:
                continue
            for target in pkg["targets"]:
                if "example" not in target["kind"] or target.get("required-features"):
                    continue
                src = pathlib.Path(target["src_path"])
                src_text = src.read_text(encoding="utf-8", errors="replace")
                # Either the example itself contains #[test], or it includes a file that does.
                if src in test_files:
                    examples_with_tests.add(target["name"])
                    continue
                for tf in test_files:
                    rel = tf.relative_to(src.parent).as_posix() if tf.is_relative_to(src.parent) else ""
                    if rel and rel in src_text:
                        examples_with_tests.add(target["name"])
                    elif tf.parent == src.parent / target["name"]:
                        examples_with_tests.add(target["name"])
        block = re.search(r"^  linux-test:\n((?:    .*\n|\s*\n)*)", ci, re.M)
        self.assertIsNotNone(block, "linux-test")
        # macOS runs them from scripts/macos_tests.py's STEPS.
        macos = (ROOT / "scripts/macos_tests.py").read_text(encoding="utf-8")
        for ex in sorted(examples_with_tests):
            self.assertIn(f"--example {ex}", block.group(1),
                          f"example `{ex}` contains #[test] but is not listed in `linux-test` in ci.yml")
            self.assertIn(f'"{ex}"', macos, f"example `{ex}` contains #[test] but is not in scripts/macos_tests.py")

    def test_core_and_ci_run_everything(self):
        self.check([
            ("vendor/taffy/src/lib.rs", ALL), ("vendor/wgpu-hal/src/vulkan/device.rs", ALL),
            ("Cargo.lock", ALL), ("Cargo.toml", ALL),
            (".cargo/config.toml", ALL), (".gitattributes", ALL),
            (".github/workflows/ci.yml", ALL), (".github/actions/linux-setup/action.yml", ALL),
            (".github/ci/gate_base.py", ("perf",)),
            # The planner and admission: their unit tests run in plan; no test job.
            (".github/ci/plan.py", ()), (".github/ci/admit.py", ()), (".github/ci/prune_caches.py", ()),
            ("something/new.txt", ALL),  # unknown: everything
        ])

    def test_crate_jobs_are_the_manifests(self):
        """CRATE_JOBS is what `cargo metadata` says each package reaches (`plan.py --crates`)."""
        try:
            listed = subprocess.run(["cargo", "metadata", "--format-version", "1", "--no-deps", "--offline"],
                                    cwd=ROOT, capture_output=True, text=True, timeout=120)
        except (OSError, subprocess.TimeoutExpired):
            self.skipTest("no cargo")
        if listed.returncode != 0:
            self.skipTest("no full checkout")
        import json
        made = plan.crate_jobs(json.loads(listed.stdout), str(ROOT))
        self.assertEqual({d: set(j) for d, j in made.items()}, {d: set(j) for d, j in plan.CRATE_JOBS.items()},
                         "run `python3 .github/ci/plan.py --crates` and update CRATE_JOBS")

    def test_patterns_still_name_files(self):
        """Each platform pattern matches a tracked file: a rename doesn't leave a rule behind."""
        listed = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True)
        files = listed.stdout.split()
        if listed.returncode != 0 or not any(f.startswith("crates/") for f in files):
            self.skipTest("no full checkout")
        for pattern in plan.WINDOWS_ONLY + plan.MACOS_ONLY + plan.LINUX_ONLY:
            glob = plan._glob(pattern)
            self.assertTrue(any(glob.match(f) for f in files), pattern)

    def test_glob(self):
        self.assertTrue(plan._glob("crates/*/tests/**").match("crates/zgx/tests/a/b.rs"))
        self.assertFalse(plan._glob("crates/*/tests/**").match("crates/zgx/src/tests/b.rs"))
        self.assertTrue(plan._glob("*.md").match("AGENTS.md"))
        self.assertFalse(plan._glob("*.md").match("docs/AGENTS.md"))
        self.assertTrue(plan._glob("vendor/**/*.md").match("vendor/winit/src/changelog/v0.8.md"))


class SelectTests(unittest.TestCase):
    def reserve(self, jobs):
        return plan.reservation(plan.jobs_to_run(*plan.suites_of(jobs)))

    def test_docs_only_runs_nothing(self):
        jobs, _ = plan.select(["docs/layout.md", "site/a.html", "CHANGELOG.md"], "pull_request")
        self.assertFalse(any(jobs.values()))
        self.assertEqual(self.reserve(jobs), {"linux": 1, "windows": 0, "macos": 0})
        jobs, _ = plan.select(["docs/layout.md"], "push")
        self.assertFalse(any(jobs.values()))  # main too: nothing to measure

    def test_platform_change(self):
        jobs, why = plan.select(["crates/zgx-gpu/src/dx12_fill.rs"], "pull_request")
        self.assertEqual({j for j, on in jobs.items() if on}, set(WINDOWS))
        self.assertEqual(why["windows-d3d11"], "`crates/zgx-gpu/src/dx12_fill.rs`")
        self.assertEqual(plan.format_reservation(self.reserve(jobs)), "linux=1 windows=2 macos=0")

    def test_odin_change(self):
        jobs, _ = plan.select(["bindings/odin/zgx.odin"], "pull_request")
        self.assertEqual({j for j, on in jobs.items() if on}, {"linux-odin"})
        self.assertEqual(self.reserve(jobs), {"linux": 2, "windows": 0, "macos": 0})
        flags = plan.job_flags(plan.jobs_to_run(*plan.suites_of(jobs)))
        self.assertEqual({j for j, on in flags.items() if on}, {"linux-odin"})

    def test_core_change(self):
        jobs, _ = plan.select(["crates/zgx/src/layout.rs", "docs/layout.md"], "pull_request")
        self.assertTrue(all(on for job, on in jobs.items() if job not in (plan.PERF_XEON, "macos-package")))
        # macos-metal runs in macos's job: one macOS runner (plan.FOLDED).
        self.assertEqual(self.reserve(jobs), {"linux": 10, "windows": 2, "macos": 1})
        # On xeon, perf's parts are one job there: two hosted runners fewer.
        plan.use_xeon(jobs, {"perf": "`x`"}, "xeon")
        self.assertTrue(jobs[plan.PERF_XEON])
        self.assertFalse(any(jobs[part] for part in plan.PERF_PARTS))
        self.assertEqual(self.reserve(jobs), {"linux": 8, "windows": 2, "macos": 1})

    def test_perf_on_pull_requests_only_for_what_it_measures_or_the_label(self):
        tests_only = ["crates/zgx/tests/overlays.rs"]
        jobs, _ = plan.select(tests_only, "pull_request")
        self.assertFalse(any(jobs[job] for job in PERF))
        jobs, why = plan.select(tests_only, "pull_request", {"ci:perf"})
        self.assertTrue(all(jobs[job] for job in PERF))
        for job in PERF:
            self.assertIn("ci:perf", why[job])
        jobs, _ = plan.select(["crates/zgx-desktop/src/x11_startup.rs"], "pull_request")
        self.assertFalse(jobs["perf"])  # linked, but no headless scene runs it

    def test_perf_takes_xeon_only_when_up_free_and_ours(self):
        now = 10_000_000.0
        beat = {"name": "heartbeat", "status": "completed", "created": now - 600, "started": now - 590}
        self.assertEqual(plan.perf_runner(True, True, [beat], now), (True, "xeon"))
        for enabled, own, jobs, why in [
            (False, True, [beat], "ZGX_PERF_XEON"),
            (True, False, [beat], "fork"),
            (True, True, [], "heartbeat"),
            (True, True, [{**beat, "created": now - 3600, "started": now - 3590}], "heartbeat"),
            # Queued past ten minutes: down, though a heartbeat started since.
            (True, True, [beat, {"name": "perf-xeon", "status": "queued", "created": now - 700, "started": None}],
             "queued 11 min"),
            # Busy, two waiting already: the next perf goes to the hosted runners rather than wait.
            (True, True, [beat, *[{"name": "perf-xeon", "status": "queued", "created": now - 60, "started": None}] * 2],
             "2 perf jobs waiting"),
        ]:
            on, reason = plan.perf_runner(enabled, own, jobs, now)
            self.assertFalse(on, why)
            self.assertIn(why, reason)
        # A perf job running there is xeon up, heartbeat or not.
        running = {"name": "perf-xeon", "status": "in_progress", "created": now - 900, "started": now - 880}
        self.assertTrue(plan.perf_runner(True, True, [running], now)[0])
        # Running past the heartbeat's 45 minutes, the heartbeat waiting behind it: up.
        long = {**running, "created": now - 3600, "started": now - 3500}
        self.assertTrue(plan.perf_runner(True, True, [long], now)[0])
        # One waiting behind it, past ten minutes: a queue, xeon up; the next waits too.
        waiting = {"name": "perf-xeon", "status": "queued", "created": now - 1200, "started": None}
        self.assertEqual(plan.perf_runner(True, True, [beat, running, waiting], now), (True, "xeon"))

    def test_parity_guard_runs_where_its_scenes_draw(self):
        """linux-gpu's Chrome parity step: what the scenes draw with, the
        guard, a workflow change selecting linux-gpu, unknown changes, and
        every main push linux-gpu runs on; never without linux-gpu."""
        def guard(paths, event="pull_request", ref="refs/pull/1/merge", overrides=None):
            jobs, _ = plan.select(paths, event, overrides=overrides)
            return plan.parity(paths, event, ref, jobs)[0]
        for path in ("crates/zgx/src/compose.rs", "crates/zgx-gpu/src/lib.rs", "crates/zgx-text/src/lib.rs",
                     "vendor/wgpu/src/lib.rs", "Cargo.lock",
                     "scripts/parity/guard.py", "scripts/parity/baseline-linux.json",
                     ".github/ci/linux-image/Dockerfile"):
            self.assertTrue(guard([path]), path)
        # linux-gpu runs, its scenes untouched; or linux-gpu doesn't run.
        self.assertFalse(guard(["crates/zgx-3d/src/lib.rs"]))
        self.assertFalse(guard(["crates/zgx/tests/overlays.rs"]))
        self.assertFalse(guard(["docs/validation.md"]))
        self.assertFalse(guard(["crates/zgx-dom/tests/dom.rs"]))
        # The workflow: where its change selects linux-gpu.
        self.assertTrue(guard([plan.WORKFLOW], overrides={plan.WORKFLOW: ("linux-gpu",)}))
        self.assertFalse(guard([plan.WORKFLOW], overrides={plan.WORKFLOW: ("linux-lint",)}))
        self.assertTrue(guard(None))
        # main: with every linux-gpu run.
        self.assertTrue(guard(["crates/zgx-3d/src/lib.rs"], "push", "refs/heads/main"))
        self.assertFalse(guard(["docs/validation.md"], "push", "refs/heads/main"))

    def test_perf_with_every_main_run(self):
        jobs, _ = plan.select(["crates/zgx/tests/overlays.rs"], "push")
        self.assertTrue(all(jobs[job] for job in PERF))

    def test_unknown_changes_run_everything(self):
        for event in ("pull_request", "push", "workflow_dispatch"):
            jobs, _ = plan.select(None, event)
            self.assertTrue(all(jobs.values()), event)

    def test_renames_count_both_paths(self):
        paths = plan.paths_of([{"filename": "docs/x.md", "previous_filename": "crates/zgx/src/x.md"}])
        self.assertEqual(paths, ["docs/x.md", "crates/zgx/src/x.md"])

    def test_main_runs_each_commit_at_once(self):
        """A concurrency group per main commit, never cancelled; one per pull request
        branch, a newer push cancelling the older run. One group for main held each
        commit's run until the one before it ended (an hour behind a macOS queue)."""
        text = (ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")
        block = re.search(r"^concurrency:\n((?:  .*\n)+)", text, re.M).group(1)
        self.assertIn("group: ${{ github.workflow }}-${{ github.ref == 'refs/heads/main' && github.sha || github.ref }}\n",
                      block)
        self.assertIn("cancel-in-progress: ${{ github.ref != 'refs/heads/main' }}\n", block)

    def test_workflow_jobs_match(self):
        """ci.yml's jobs are plan.JOBS but those folded into another (plan.FOLDED), each gated on
        the plan and admission (perf-xeon on the plan alone: xeon is no runner of the shared
        pool), all in the result's needs; a job with others folded in runs for any of them, and
        each one's steps only when it is selected."""
        text = (ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")
        workflow = set(re.findall(r"^  ([\w-]+):\n(?:    #.*\n)*    needs: \[plan[\],]", text, re.M))
        self.assertEqual(workflow, set(plan.JOBS) - set(plan.FOLDED))
        for job, runner in plan.JOBS.items():
            if job in plan.FOLDED:
                continue
            block = re.search(rf"^  {re.escape(job)}:\n((?:    .*\n|\s*\n)*)", text, re.M)
            self.assertIsNotNone(block, job)
            # perf merges its parts' counts: created once they end (admit.py's LATE_JOBS).
            needs = {"perf": "needs: [plan, admit, perf-main, perf-rest, perf-xeon]",
                     plan.PERF_XEON: "needs: [plan]\n"}.get(job, "needs: [plan, admit]")
            self.assertIn(needs, block.group(1), job)
            # After the admit job's success or its skip (admission off), never its failure.
            admitted = ("${{ !cancelled() && needs.plan.result == 'success' && "
                        "contains(fromJSON('[\"success\", \"skipped\"]'), needs.admit.result)\n      && ")
            if job not in ("perf", plan.PERF_XEON):
                self.assertIn(f"    if: {admitted}", block.group(1), job)
            folded = [f for f, host in plan.FOLDED.items() if host == job]
            if folded:
                flags = " || ".join(f"fromJSON(needs.plan.outputs.jobs){plan_key}"
                                    for plan_key in [f".{job}" if "-" not in job else f"['{job}']"]
                                    + [f"['{f}']" if "-" in f else f".{f}" for f in folded])
                self.assertIn(f"&& ({flags}) }}}}\n", block.group(1), job)
                # Each one's steps on its own flag.
                for name in [job, *folded]:
                    self.assertIn(f"fromJSON(needs.plan.outputs.jobs){'.' + name if '-' not in name else repr([name])[1:-1].join('[]')}",
                                  block.group(1), name)
            else:
                gate = re.search(r"if: (?:\$\{\{ !cancelled\(\) && .*\n?.*?)?fromJSON\(needs\.plan\.outputs\.jobs\)"
                                 r"(?:\.(\w+)|\['([\w-]+)'\])(?: \}\})?\n", block.group(1))
                self.assertIsNotNone(gate, job)
                self.assertEqual(gate.group(1) or gate.group(2), job)
            runs_on = re.search(r"runs-on: (.+)\n", block.group(1)).group(1)
            if job in plan.LINUX:
                # xeon-linux or hosted, as the plan says (linux_runner), in its image or none.
                self.assertEqual(runs_on, "${{ needs.plan.outputs.linux_runner }}", job)
                self.assertIn("      image: ${{ needs.plan.outputs.linux_image }}\n", block.group(1), job)
                self.assertIn("ZGX_CACHE_KIND: ${{ needs.plan.outputs.linux_cache }}\n", block.group(1), job)
                continue
            self.assertIn({"linux": "ubuntu", "macos": "macos", "windows": "windows", "xeon": "xeon"}[runner], runs_on, job)
        needs = re.search(r"name: CI result\n\s+needs: \[(.*)\]", text).group(1)
        self.assertEqual(set(needs.replace(" ", "").split(",")), {"plan", "admit", *plan.JOBS} - set(plan.FOLDED))

    def test_result_passes_only_success_and_skipped(self):
        """`CI result` fails on anything but success or skipped: a result GitHub
        adds (`abandoned`, a job that never got a runner: #2598) fails it."""
        text = (ROOT / ".github/workflows/ci.yml").read_text()
        block = text[text.index("name: CI result"):]
        script = re.search(r"python3 - <<'EOF'\n(.*?)\n\s*EOF\n", block, re.S).group(1)
        script = "\n".join(line[10:] for line in script.splitlines())  # the run block's indent
        def passes(results):
            needs = {f"job{i}": {"result": r} for i, r in enumerate(results)}
            run = subprocess.run([sys.executable, "-c", script], env={"RESULTS": json.dumps(needs)},
                                 capture_output=True, text=True)
            return run.returncode == 0
        self.assertTrue(passes(["success", "skipped", "success"]))
        for bad in ("failure", "cancelled", "abandoned", "", None, "neutral"):
            self.assertFalse(passes(["success", bad]), bad)
        self.assertFalse(passes([]))


class LinuxOnXeonTests(unittest.TestCase):
    """The Linux jobs on xeon-linux, or hosted (plan.py's linux_runner)."""

    NOW = 1_000_000.0

    def beat(self, started_ago=60, status="completed", queued_ago=None, name="heartbeat-linux"):
        created = self.NOW - (queued_ago if queued_ago is not None else started_ago + 5)
        return {"name": name, "status": status, "created": created,
                "started": None if status == "queued" else self.NOW - started_ago}

    def test_xeon_linux_only_when_enabled_ours_built_up_and_not_behind(self):
        up = [self.beat()]
        self.assertEqual(plan.linux_runner(True, True, True, up, self.NOW), (True, "xeon-linux"))
        for args, why in [((False, True, True, up), "ZGX_LINUX_XEON"),
                          ((True, False, True, up), "fork"),
                          ((True, True, False, up), "isn't built"),
                          ((True, True, None, up), "couldn't tell"),
                          ((True, True, True, []), "heartbeat"),
                          ((True, True, True, [self.beat(started_ago=46 * 60)]), "heartbeat"),
                          ((True, True, True, up + [self.beat(status="queued", queued_ago=11 * 60, name="linux-test")]),
                           "queued 11 min"),
                          ((True, True, True, up + [self.beat(status="queued", queued_ago=60)] * plan.XEON_LINUX_BEHIND),
                           "wait for xeon-linux")]:
            on, reason = plan.linux_runner(*args, self.NOW)
            self.assertFalse(on, why)
            self.assertTrue(reason.startswith("hosted: "), reason)
            self.assertIn(why, reason)
        # A few waiting is what it is for: still xeon-linux.
        few = up + [self.beat(status="queued", queued_ago=60)] * (plan.XEON_LINUX_BEHIND - 1)
        self.assertTrue(plan.linux_runner(True, True, True, few, self.NOW)[0])

    def test_a_push_to_main_waits_for_xeon_linux_to_write_its_caches(self):
        up = [self.beat()]
        behind = up + [self.beat(status="queued", queued_ago=11 * 60, name="linux-test")] * plan.XEON_LINUX_BEHIND
        self.assertFalse(plan.linux_runner(True, True, True, behind, self.NOW)[0])
        on, why = plan.linux_runner(True, True, True, behind, self.NOW, waits="main's push writes its warm caches")
        self.assertTrue(on)
        self.assertIn("warm caches", why)
        # Not when xeon-linux is down, a fork's, or its image isn't built.
        for args in [(True, True, True, []), (True, True, True, [self.beat(started_ago=46 * 60)]),
                     (True, False, True, up), (True, True, False, up), (False, True, True, up)]:
            self.assertFalse(plan.linux_runner(*args, self.NOW, waits="a batch")[0], args)

    def test_under_a_backlog_one_run_in_a_share_takes_xeon_linux(self):
        few = plan.XEON_BACKLOG_RUNS - 1
        for run in range(plan.XEON_LINUX_SHARE * 2):
            self.assertEqual(plan.backlog_share(few, run), (True, "xeon-linux"))
        many = [plan.backlog_share(plan.XEON_BACKLOG_RUNS, run) for run in range(plan.XEON_LINUX_SHARE * 3)]
        self.assertEqual(sum(on for on, _ in many), 3)
        self.assertTrue(all(why.startswith("hosted: ") and "runs queued" in why for on, why in many if not on))
        on, why = plan.backlog_share(None, 0)
        self.assertFalse(on)
        self.assertIn("couldn't count", why)

    def test_linux_on_xeon_reserves_no_hosted_runner(self):
        jobs = {job: job in plan.LINUX for job in plan.JOBS}
        running = plan.jobs_to_run(*plan.suites_of(jobs))
        self.assertEqual(plan.reservation(running)["linux"], 1 + len(plan.LINUX))
        self.assertEqual(plan.reservation(plan.on_xeon_linux(running))["linux"], 1)  # `CI result` alone
        self.assertEqual(plan.job_flags(plan.on_xeon_linux(running)), plan.job_flags(running))

    def test_the_image_tag_names_its_inputs(self):
        import linux_image
        import tempfile
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d)
            for name in linux_image.INPUTS:
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                (root / name).write_text(name)
            first = linux_image.tag(root)
            self.assertRegex(first, r"^[0-9a-f]{16}$")
            self.assertEqual(linux_image.tag(root), first)
            for name in linux_image.INPUTS:
                (root / name).write_text(name + " changed")
                self.assertNotEqual(linux_image.tag(root), first, name)
                (root / name).write_text(name)
        # Every input is in the image workflow's paths, so a change to one builds it.
        workflow = (ROOT / ".github/workflows/linux-image.yml").read_text()
        for name in linux_image.INPUTS:
            self.assertTrue(name in workflow or name.startswith(".github/ci/linux-image/"), name)

    def test_the_image_check_reads_ghcr_and_says_no_on_404(self):
        import io
        import linux_image
        calls = []

        def opener(request, timeout):
            calls.append(request)
            if "token" in request.full_url:
                return io.BytesIO(b'{"token": "t"}')
            raise urllib.error.HTTPError(request.full_url, 404, "no", {}, None)
        self.assertFalse(linux_image.exists("abc", "secret", opener))
        self.assertTrue(calls[0].full_url.startswith("https://ghcr.io/token"))
        self.assertEqual(calls[1].get_method(), "HEAD")
        self.assertTrue(calls[1].full_url.endswith("/manifests/abc"))
        self.assertTrue(linux_image.exists("abc", "secret", lambda r, timeout: io.BytesIO(b'{"token": "t"}')))


class MainMovedOnTests(unittest.TestCase):
    """A main run that main has moved past leaves to the later runs what they test too."""

    CRATE = "crates/zgx/src/lib.rs"
    DOCS = "docs/layout.md"

    def test_a_job_a_later_push_selects_is_left_to_it_and_perf_stays(self):
        jobs, why = plan.select([self.CRATE], "push")
        ran = {job for job, on in jobs.items() if on}
        left = plan.leave_to_later(jobs, why, [self.CRATE], "abcdef1234567")
        self.assertTrue(left)
        self.assertTrue(jobs["perf"], "this commit's own measurement")
        for part in plan.PERF_PARTS:
            self.assertEqual(jobs[part], True)
        for job in left:
            self.assertFalse(jobs[job])
            self.assertIn("main moved on to abcdef123", why[job])
        self.assertEqual(set(left) | {"perf", *plan.PERF_PARTS}, ran)

    def test_nothing_is_left_to_a_later_push_that_does_not_select_it(self):
        jobs, why = plan.select([self.CRATE], "push")
        before = dict(jobs)
        self.assertEqual(plan.leave_to_later(jobs, why, [self.DOCS], "abcdef1234567"), [])
        self.assertEqual(jobs, before)

    def test_later_pushes_stand_in_only_when_strictly_ahead_listed_and_run(self):
        commit = lambda message: {"commit": {"message": message}}
        files = [{"filename": self.CRATE, "status": "modified"}]
        cases = [({"status": "ahead", "files": files, "commits": [commit("Faster layout")]}, [self.CRATE]),
                 ({"status": "diverged", "files": files, "commits": []}, None),
                 ({"status": "ahead", "files": files, "commits": [commit("Docs [skip ci]")]}, None),
                 ({"status": "ahead", "files": [{"filename": "a"}] * 300, "commits": []}, None),
                 ({"status": "ahead", "commits": []}, None)]
        real = plan.api
        try:
            for answer, expected in cases:
                plan.api = lambda path, answer=answer: answer
                self.assertEqual(plan.later_pushes("o/r", "a", "b"), expected, answer.get("status"))
        finally:
            plan.api = real


class WorkflowChangeTests(unittest.TestCase):
    """A change to ci.yml or an action runs the jobs whose lines it changes."""

    text = (ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")

    def edit(self, job, old, new):
        parts = plan.workflow_parts(self.text)
        self.assertIn(old, parts[job], job)
        start = self.text.index(parts[job])
        return self.text[:start] + parts[job].replace(old, new, 1) + self.text[start + len(parts[job]):]

    def test_its_parts_are_its_jobs(self):
        parts = plan.workflow_parts(self.text)
        # Every line is in one part.
        self.assertEqual("".join(parts.values()), self.text.replace("\njobs:\n", "", 1))
        self.assertTrue(set(plan.JOBS) - set(plan.FOLDED) <= set(parts), set(plan.JOBS) - set(parts))
        self.assertEqual(set(parts) - set(plan.JOBS), {"", "plan", "admit", "result"})

    def test_a_job_changed_runs_that_job(self):
        self.assertEqual(plan.workflow_jobs(self.text, self.text), ())
        # A job others are folded into: those too, whose steps its lines hold.
        self.assertEqual(plan.workflow_jobs(self.text, self.edit("macos", "    needs:", "    # a note\n    needs:")),
                         ("macos", "macos-metal", "macos-package"))
        self.assertEqual(plan.workflow_jobs(self.text, self.edit("windows", "    needs:", "    # a note\n    needs:")),
                         ("windows",))
        self.assertEqual(plan.workflow_jobs(self.text, self.edit("linux-test", "    needs:", "    # a note\n    needs:")),
                         ("linux-test",))
        # A perf part: perf, which runs its parts.
        self.assertEqual(plan.workflow_jobs(self.text, self.edit("perf-main", "    needs:", "    # a note\n    needs:")),
                         ("perf",))

    def test_anything_else_changed_runs_everything(self):
        for job in ("plan", "admit", "result"):
            self.assertEqual(plan.workflow_jobs(self.text, self.edit(job, "    runs-on:", "    # a note\n    runs-on:")),
                             plan.ALL, job)
        header = self.text.replace("\njobs:\n", "\n# a note\njobs:\n", 1)
        self.assertEqual(plan.workflow_jobs(self.text, header), plan.ALL)
        added = self.text + "  newcomer:\n    runs-on: ubuntu-24.04\n"
        self.assertEqual(plan.workflow_jobs(self.text, added), plan.ALL)
        self.assertEqual(plan.workflow_jobs("not a workflow", self.text), plan.ALL)

    def test_an_action_runs_the_jobs_using_it(self):
        parts = plan.workflow_parts(self.text)
        for action in sorted({m for t in parts.values()
                              for m in re.findall(r"uses: \./\.github/actions/([\w-]+)", t)}):
            got = plan.action_jobs(self.text, f".github/actions/{action}/action.yml")
            users = {job for job, t in parts.items() if f"uses: ./.github/actions/{action}" in t}
            if users - set(plan.JOBS):
                self.assertEqual(got, plan.ALL, action)
                continue
            want = {"perf" if u in plan.PERF_PARTS + (plan.PERF_XEON,) else u for u in users}
            want |= {f for f, host in plan.FOLDED.items() if host in users}
            self.assertEqual(set(got), want, action)
        # The Linux jobs' setup: no macOS job.
        self.assertFalse(set(plan.action_jobs(self.text, ".github/actions/linux-setup/action.yml")) & set(plan.MACOS))
        self.assertEqual(plan.action_jobs(self.text, ".github/actions/nobody-uses-it/action.yml"), plan.ALL)

    def test_select_reads_the_overrides(self):
        jobs, why = plan.select([plan.WORKFLOW], "pull_request", overrides={plan.WORKFLOW: ("macos-metal",)})
        self.assertEqual({job for job, on in jobs.items() if on}, {"macos-metal"})
        jobs, _ = plan.select([plan.WORKFLOW], "pull_request")
        self.assertTrue(all(jobs[job] for job in plan.ALL))


class AdmittingTests(unittest.TestCase):
    def test_the_admit_job_runs_only_with_admission_on(self):
        """Off (as admit.py reads CI_ADMISSION), or with no job to run, there is no admit job."""
        some, none = {"linux-test": True, "macos": False}, {"linux-test": False}
        for setting in (None, "", "on", "ON"):
            self.assertTrue(plan.admitting(some, setting), setting)
            self.assertFalse(plan.admitting(none, setting), setting)
        for setting in ("off", "Off", "false", "0"):
            self.assertFalse(plan.admitting(some, setting), setting)


class VendoredTests(unittest.TestCase):
    def test_admit_is_zerons(self):
        """admit.py below its header is byte for byte the zeron commit its header names."""
        lines = (HERE / "admit.py").read_bytes().splitlines(keepends=True)
        header = 1
        while lines[header].startswith(b"#"):
            header += 1
        upstream = re.search(rb"upstream sha256: ([0-9a-f]{64})", b"".join(lines[:header])).group(1).decode()
        body = lines[0] + b"".join(lines[header:])
        self.assertEqual(hashlib.sha256(body).hexdigest(), upstream)


if __name__ == "__main__":
    unittest.main()
