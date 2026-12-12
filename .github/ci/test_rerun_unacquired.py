#!/usr/bin/env python3
"""rerun_unacquired.py: a run whose jobs failed only for want of a runner is
run again, anything else is left."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rerun_unacquired as r  # noqa: E402

LEFT = ["The job was not acquired by Runner of type hosted even after multiple attempts",
        "Due to capacity constraints, jobs targeting macOS arm64 runners may experience longer queue times."]


def run(**over):
    return {"id": 7, "conclusion": "failure", "run_attempt": 1, "head_branch": "pr", **over}


def job(id, name, conclusion="success", steps=True):
    return {"id": id, "name": name, "conclusion": conclusion, "steps": [{"name": "s"}] if steps else []}


JOBS = [job(1, "linux-test"), job(2, "macos", "cancelled", steps=False), job(3, "macos-metal"),
        job(4, "windows", "skipped", steps=False), job(5, "CI result", "failure")]


class RerunTests(unittest.TestCase):
    def test_a_job_never_given_a_runner_is_run_again(self):
        self.assertEqual(r.verdict(run(), JOBS, {2: LEFT}, 7), (True, "no runner for macos"))

    def test_a_job_that_ran_and_failed_is_a_result(self):
        jobs = JOBS + [job(6, "linux-probes", "failure")]
        self.assertFalse(r.verdict(run(), jobs, {2: LEFT}, 7)[0])

    def test_a_job_cancelled_otherwise_is_left(self):
        # A newer push's concurrency cancel, or a person's: no such annotation.
        self.assertFalse(r.verdict(run(), JOBS, {2: []}, 7)[0])

    def test_a_job_cancelled_while_running_is_left(self):
        jobs = [job(2, "macos", "cancelled"), job(5, "CI result", "failure")]
        self.assertFalse(r.verdict(run(), jobs, {2: LEFT}, 7)[0])

    def test_a_newer_run_on_the_branch_is_left_alone(self):
        self.assertEqual(r.verdict(run(), JOBS, {2: LEFT}, 9), (False, "run 9 is newer on pr"))

    def test_attempts_end(self):
        self.assertTrue(r.verdict(run(run_attempt=2), JOBS, {2: LEFT}, 7)[0])
        self.assertFalse(r.verdict(run(run_attempt=r.MAX_ATTEMPTS), JOBS, {2: LEFT}, 7)[0])

    def test_only_failed_runs(self):
        self.assertFalse(r.verdict(run(conclusion="cancelled"), JOBS, {2: LEFT}, 7)[0])
        self.assertFalse(r.verdict(run(), [job(5, "CI result", "failure")], {}, 7)[0])


if __name__ == "__main__":
    unittest.main()
