#!/usr/bin/env python3
"""linux_smokes.py keeps the cores of probes' processes that die on a signal
and reads each with gdb: where the kernel is told to write them, and which
probe each belongs to."""
import os
import pathlib
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import linux_smokes  # noqa: E402


class CoreTests(unittest.TestCase):
    def test_the_kernel_is_told_to_write_cores_into_the_evidence(self):
        with tempfile.TemporaryDirectory() as work:
            work = pathlib.Path(work)
            pattern = work / "core_pattern"
            pattern.write_text("|/usr/share/apport/apport -p%p\n")
            with patch.object(linux_smokes.resource, "getrlimit", return_value=(0, 4096)), \
                    patch.object(linux_smokes.resource, "setrlimit") as limit:
                cores, why = linux_smokes.keep_cores(work / "zgx-cores", pattern)
            self.assertEqual((cores, why), (work / "zgx-cores", None))
            self.assertEqual(pattern.read_text(), f"{work}/zgx-cores/core.%E.%p")
            limit.assert_called_with(linux_smokes.resource.RLIMIT_CORE, (4096, 4096))

    def test_cores_not_kept_say_why(self):
        with tempfile.TemporaryDirectory() as work:
            work = pathlib.Path(work)
            with patch.object(linux_smokes.resource, "getrlimit", return_value=(0, 0)), \
                    patch.object(linux_smokes.resource, "setrlimit"):
                cores, why = linux_smokes.keep_cores(work / "zgx-cores", work / "core_pattern")
            self.assertIsNone(cores)
            self.assertIn("limit is 0", why)
            # A pattern that can't be changed (a container's, its host's).
            unwritable = work / "absent" / "core_pattern"
            with patch.object(linux_smokes.resource, "getrlimit", return_value=(0, 4096)), \
                    patch.object(linux_smokes.resource, "setrlimit"), \
                    patch.object(linux_smokes.subprocess, "run"):
                cores, why = linux_smokes.keep_cores(work / "zgx-cores", unwritable)
            self.assertIsNone(cores)
            self.assertIn("can't be read", why)

    def test_each_core_is_read_against_its_executable_and_named_for_its_probes(self):
        with tempfile.TemporaryDirectory() as work:
            work = pathlib.Path(work)
            core = work / "core.!work!target!debug!examples!web_view_schemes.4242"
            core.write_bytes(b"\x7fELF")
            now = time.time()
            os.utime(core, (now, now))
            spans = [("web-view-schemes", now - 30, now + 0.5), ("gallery", now - 300, now - 200)]

            class Ran:
                stdout = "Thread 1 (LWP 4242):\n#0  0x0 in WebKit::something ()\n"
            with patch.object(linux_smokes.subprocess, "run", return_value=Ran) as gdb:
                found = linux_smokes.backtraces(work, spans)
            self.assertEqual(len(found), 1)
            _, executable, probes, text = found[0]
            self.assertEqual(executable, "/work/target/debug/examples/web_view_schemes")
            self.assertEqual(probes, ["web-view-schemes"])
            self.assertIn(executable, gdb.call_args.args[0])
            self.assertEqual((work / (core.name + ".bt.txt")).read_text(), text)
            # A backtrace already written is no core.
            with patch.object(linux_smokes.subprocess, "run", return_value=Ran):
                self.assertEqual(len(linux_smokes.backtraces(work, spans)), 1)


if __name__ == "__main__":
    unittest.main()
