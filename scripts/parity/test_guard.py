#!/usr/bin/env python3
"""guard.py's checks and blessing, on made-up runs (no Chrome, no GPU)."""
import io
import json
import os
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cdp  # noqa: E402
import guard  # noqa: E402


def report(means, noise=0.0, boxes=0.0):
    """A run.py report.json: one scale, scenes with these means."""
    scenes = {name: {"category": "shapes", "mean": m, "far": 0.0, "edges": 0.0} for name, m in means.items()}
    geometry = {name: {"boxes": {"max": boxes, "mean": boxes, "far": 0, "count": 4},
                       "baselines": None, "glyphs": None} for name in means}
    return {"1": {
        "pixels": {"scenes": scenes, "categories": {}},
        "noise floor": {"scenes": {n: {"mean": noise, "far": 0.0, "edges": 0.0} for n in means}, "categories": {}},
        "geometry": {"scenes": geometry, "categories": {}},
    }}


class GuardTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="parity-guard-test-")
        self.baseline = os.path.join(self.dir, "baseline.json")

    def run_dir(self, data, name):
        path = os.path.join(self.dir, name)
        os.makedirs(path, exist_ok=True)
        with open(os.path.join(path, "report.json"), "w") as f:
            json.dump(data, f)
        with open(os.path.join(path, "report.txt"), "w") as f:
            f.write("report\n")
        return path

    def check(self, data, diffs=None):
        out = io.StringIO()
        with redirect_stdout(out):
            code = guard.check(self.baseline, self.run_dir(data, "now"), diffs)
        return code, out.getvalue()

    def bless(self, *runs):
        paths = [os.path.join(self.run_dir(r, f"run{i}"), "report.json") for i, r in enumerate(runs)]
        with redirect_stdout(io.StringIO()):
            guard.bless(self.baseline, paths)
        with open(self.baseline) as f:
            return json.load(f)

    def test_tolerance_covers_the_spread_twice_and_a_floor(self):
        base = self.bless(report({"a": 1.00, "b": 0.5}), report({"a": 1.10, "b": 0.5}), report({"a": 1.05, "b": 0.5}))
        self.assertEqual(base["scales"]["1"]["a"]["mean"], [1.05, 0.2])
        self.assertEqual(base["scales"]["1"]["b"]["mean"], [0.5, guard.FLOOR["mean"]])
        self.assertEqual(base["scales"]["1"]["a"]["boxes.max"], [0.0, guard.FLOOR["geometry"]])

    def test_the_noise_floor_widens_a_mean_s_tolerance(self):
        base = self.bless(report({"a": 1.0}, noise=0.3))
        self.assertEqual(base["scales"]["1"]["a"]["mean"], [1.0, 0.3])

    def test_within_tolerance_passes(self):
        self.bless(report({"a": 1.0, "b": 0.5}))
        code, out = self.check(report({"a": 1.015, "b": 0.49}))
        self.assertEqual(code, 0, out)

    def test_worse_and_better_both_fail_by_name(self):
        self.bless(report({"a": 1.0, "b": 0.5, "c": 0.2}))
        code, out = self.check(report({"a": 1.5, "b": 0.1, "c": 0.2}))
        self.assertEqual(code, 1)
        self.assertIn("| a | 1x | mean worse | 1.0 | 1.5 |", out)
        self.assertIn("| b | 1x | mean better | 0.5 | 0.1 |", out)
        self.assertNotIn("| c |", out)

    def test_report_only_warns_and_still_says_what_moved(self):
        self.bless(report({"a": 1.0}))
        out = io.StringIO()
        with redirect_stdout(out):
            code = guard.check(self.baseline, self.run_dir(report({"a": 2.0}), "now"), None, report_only=True)
        self.assertEqual(code, 1)
        self.assertIn("::warning title=Chrome parity::a at 1x: mean worse", out.getvalue())
        self.assertIn("(reported, not enforced)", out.getvalue())
        self.assertNotIn("::error", out.getvalue())

    def test_geometry_that_moves_fails(self):
        self.bless(report({"a": 1.0}))
        code, out = self.check(report({"a": 1.0}, boxes=1.0))
        self.assertEqual(code, 1)
        self.assertIn("boxes.max worse", out)

    def test_a_known_difference_is_left_out_where_it_is_known(self):
        def at(scale, means):
            return {scale: report(means)["1"]}

        def both(means_1x, means_2x):
            return {**at("1", means_1x), **at("2", means_2x)}

        with mock.patch("platform.system", return_value="Darwin"):
            base = self.bless(both({"text_emoji": 6.0, "a": 1.0}, {"text_emoji": 1.6, "a": 1.0}))
            self.assertNotIn("text_emoji", base["scales"]["1"])
            self.assertIn("text_emoji", base["scales"]["2"])
            code, out = self.check(both({"text_emoji": 9.0, "a": 1.0}, {"text_emoji": 1.6, "a": 1.0}))
            self.assertEqual(code, 0, out)
            self.assertIn("text_emoji at 1x: not checked here, a known difference", out)
            code, out = self.check(both({"text_emoji": 6.0, "a": 1.0}, {"text_emoji": 3.0, "a": 1.0}))
            self.assertEqual(code, 1)
            self.assertIn("| text_emoji | 2x | mean worse |", out)
        with mock.patch("platform.system", return_value="Linux"):
            self.bless(report({"text_emoji": 6.0}))
            code, out = self.check(report({"text_emoji": 9.0}))
            self.assertEqual(code, 1)
            self.assertIn("| text_emoji | 1x | mean worse |", out)

    def test_new_and_gone_scenes_fail(self):
        self.bless(report({"a": 1.0, "b": 1.0}))
        code, out = self.check(report({"a": 1.0, "new": 1.0}))
        self.assertEqual(code, 1)
        self.assertIn("| new | 1x | not in the baseline |", out)
        self.assertIn("| b | 1x | gone from the run |", out)

    def test_a_run_where_nothing_moved_still_leaves_its_report_to_bless_from(self):
        self.bless(report({"a": 1.0}))
        diffs = os.path.join(self.dir, "diffs")
        code, _ = self.check(report({"a": 1.0}), diffs)
        self.assertEqual(code, 0)
        for name in ("report.json", "report.txt"):
            self.assertTrue(os.path.exists(os.path.join(diffs, name)), name)

    def test_a_moved_scene_s_pictures_and_where_they_differ(self):
        self.bless(report({"a": 1.0}))
        now = self.run_dir(report({"a": 2.0}), "now")
        white, grey = (255, 255, 255), (200, 200, 200)
        write_png(os.path.join(now, "a@1x.zgx.png"), [[white, grey], [white, white]])
        write_png(os.path.join(now, "a@1x.chrome.png"), [[white, white], [white, white]])
        diffs = os.path.join(self.dir, "diffs")
        with redirect_stdout(io.StringIO()):
            self.assertEqual(guard.check(self.baseline, now, diffs), 1)
        for name in ("a@1x.zgx.png", "a@1x.chrome.png", "a@1x.diff.png", "report.json"):
            self.assertTrue(os.path.exists(os.path.join(diffs, name)), name)
        _, _, rows = guard.read_png(os.path.join(diffs, "a@1x.diff.png"))
        self.assertEqual(rows[0][0], (0, 0, 0))
        self.assertEqual(rows[0][1], (220, 55, 55))  # 55 apart, four times as bright


def write_png(path, rows):
    """An RGB PNG of `rows` (rows of (r, g, b)), every filter kind used."""
    import struct
    import zlib
    raw = bytearray()
    for y, row in enumerate(rows):
        kind = y % 5
        raw.append(kind)
        line = bytes(c for p in row for c in p)
        prev = bytes(c for p in rows[y - 1] for c in p) if y else bytes(len(line))
        for i, v in enumerate(line):
            a = line[i - 3] if i >= 3 else 0
            b = prev[i]
            c = prev[i - 3] if i >= 3 else 0
            p = a + b - c
            paeth = a if abs(p - a) <= abs(p - b) and abs(p - a) <= abs(p - c) else b if abs(p - b) <= abs(p - c) else c
            raw.append((v - (0, a, b, (a + b) // 2, paeth)[kind]) & 255)

    def chunk(k, body):
        return struct.pack(">I", len(body)) + k + body + struct.pack(">I", zlib.crc32(k + body))

    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", len(rows[0]), len(rows), 8, 2, 0, 0, 0))
                + chunk(b"IDAT", zlib.compress(bytes(raw))) + chunk(b"IEND", b""))


class ScrollbarFlagsTests(unittest.TestCase):
    """Chrome's scrollbars as a page asks: overlay on Linux and Windows
    unless it asks for classic ones, as the mark says."""

    def page(self, text):
        with tempfile.NamedTemporaryFile("w", suffix=".html", delete=False) as f:
            f.write(text)
        self.addCleanup(os.remove, f.name)
        return f.name

    def test_overlay_on_linux_and_windows_unless_classic(self):
        plain, classic = self.page("<p>overlay</p>"), self.page(cdp.CLASSIC_MARK + "<p>classic</p>")
        for system in ("Linux", "Windows"):
            with mock.patch("platform.system", return_value=system):
                self.assertEqual(cdp.scrollbar_flags(plain), cdp.OVERLAY_FLAGS)
                self.assertEqual(cdp.scrollbar_flags(classic), [])
                self.assertEqual(cdp.classic_target(classic), ("about:blank",))
        with mock.patch("platform.system", return_value="Darwin"):
            self.assertEqual(cdp.scrollbar_flags(plain), [])
            self.assertEqual(cdp.classic_target(classic), ("-AppleShowScrollBars", "Always"))


if __name__ == "__main__":
    unittest.main()
