#!/usr/bin/env python3
"""run.py's refusal of a chrome_parity that isn't this checkout's (no Chrome, no GPU)."""
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import run  # noqa: E402


class StaleBuildTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = os.path.join(self.dir.name, "zgx")
        self.main = self.write(self.root, "crates/zgx-gpu/examples/chrome_parity.rs")
        self.lib = self.write(self.root, "crates/zgx-gpu/src/lib with space.rs")
        self.binary = os.path.join(self.root, "target/debug/examples/chrome_parity")
        self.at(self.main, 100)
        self.at(self.lib, 100)

    def tearDown(self):
        self.dir.cleanup()

    def write(self, root, name, text=""):
        path = os.path.join(root, name)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as f:
            f.write(text)
        return path

    def at(self, path, mtime):
        os.utime(path, (mtime, mtime))

    def build(self, *sources, mtime=200):
        """A binary linked at `mtime`, with cargo's dep-info listing `sources`."""
        listed = " ".join(s.replace(" ", "\\ ") for s in sources)
        self.write(self.root, "target/debug/examples/chrome_parity.d", f"{self.binary}: {listed}\n\n{sources[0]}:\n")
        self.write(self.root, "target/debug/examples/chrome_parity")
        self.at(self.binary, mtime)

    def test_a_binary_newer_than_its_sources_runs(self):
        self.build(self.main, self.lib)
        self.assertIsNone(run.stale_build(self.binary, self.root))

    def test_a_source_changed_after_the_build_is_refused(self):
        # A build that failed after a checkout: the old binary, older sources.
        self.build(self.main, self.lib)
        self.at(self.lib, 300)
        self.assertIn("lib with space.rs changed after it was built", run.stale_build(self.binary, self.root))

    def test_a_source_gone_is_refused(self):
        self.build(self.main, self.lib)
        os.remove(self.lib)
        self.assertIn("is gone", run.stale_build(self.binary, self.root))

    def test_another_checkouts_build_is_refused(self):
        # One target directory shared by two worktrees holds the other's build.
        other = self.write(self.dir.name, "other/crates/zgx-gpu/examples/chrome_parity.rs")
        self.at(other, 100)
        self.build(other, self.lib)
        why = run.stale_build(self.binary, self.root)
        self.assertIn("built from", why)
        self.assertIn("other", why)

    def test_no_dep_info_is_refused(self):
        self.write(self.root, "target/debug/examples/chrome_parity")
        self.assertIn("can't be read", run.stale_build(self.binary, self.root))

    def test_dep_info_unescapes_spaces(self):
        self.assertEqual(
            run.dep_info_sources("/t/bin: /a\\ b.rs /c.rs\n\n/a\\ b.rs:\n"),
            ["/a b.rs", "/c.rs"],
        )


if __name__ == "__main__":
    unittest.main()
