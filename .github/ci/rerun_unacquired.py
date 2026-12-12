#!/usr/bin/env python3
"""Whether a finished CI run failed only because GitHub never gave some of
its jobs a runner, and if so its failed jobs to run again
(.github/workflows/ci-rerun.yml).

    rerun_unacquired.py <run id>

Prints `rerun <why>` or `leave <why>`. GitHub cancels a hosted job it could
not place after an hour or more in the queue ("The job was not acquired by
Runner of type hosted even after multiple attempts"): on Dec 8 2026, 19 of
112 macOS jobs ended so, on its arm64 pool's capacity ("Due to capacity
constraints, jobs targeting macOS arm64 runners may experience longer queue
times"), and each such run waited for someone to rerun it by hand. Such a job
ran no step, so nothing about the change is known; running it again is
what that person did.

A run is left as it is when any failed job ran (a failure or a timeout is a
result), when a newer run of the workflow on its branch exists (rerunning
would join its concurrency group and cancel the newer one), or after
MAX_ATTEMPTS.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys

NOT_ACQUIRED = "was not acquired by Runner"
# A run's first attempt and two reruns: past that the queue is not passing.
MAX_ATTEMPTS = 3
# The job that sums up the others: it fails because they did.
RESULT = "CI result"


def verdict(run: dict, jobs: list[dict], annotations: dict[int, list[str]], newest: int) -> tuple[bool, str]:
    """Whether to rerun `run`'s failed jobs (`jobs`: its attempt's, with
    `annotations` by job id), `newest` being the id of the newest run of its
    workflow on its branch."""
    if run["conclusion"] != "failure":
        return False, f"it ended {run['conclusion']}"
    if run["run_attempt"] >= MAX_ATTEMPTS:
        return False, f"attempt {run['run_attempt']} of {MAX_ATTEMPTS}"
    if newest != run["id"]:
        return False, f"run {newest} is newer on {run['head_branch']}"
    failed = [j for j in jobs if j["conclusion"] not in ("success", "skipped", "neutral") and j["name"] != RESULT]
    if not failed:
        return False, "no job failed but its result"
    for job in failed:
        if job["conclusion"] != "cancelled" or job.get("steps"):
            return False, f"{job['name']} ran ({job['conclusion']})"
        if not any(NOT_ACQUIRED in message for message in annotations.get(job["id"], [])):
            return False, f"{job['name']} was cancelled, not left without a runner"
    return True, "no runner for " + ", ".join(sorted(j["name"] for j in failed))


def api(path: str) -> dict | list:
    return json.loads(subprocess.run(["gh", "api", path], capture_output=True, text=True, check=True).stdout)


def main() -> None:
    repo, run_id = os.environ["GITHUB_REPOSITORY"], sys.argv[1]
    run = api(f"repos/{repo}/actions/runs/{run_id}")
    jobs = api(f"repos/{repo}/actions/runs/{run_id}/attempts/{run['run_attempt']}/jobs?per_page=100")["jobs"]
    annotations = {
        j["id"]: [a["message"] for a in api(f"repos/{repo}/check-runs/{j['id']}/annotations")]
        for j in jobs if j["conclusion"] == "cancelled" and not j.get("steps")
    }
    runs = api(f"repos/{repo}/actions/workflows/{run['workflow_id']}/runs"
               f"?branch={run['head_branch']}&per_page=1")["workflow_runs"]
    rerun, why = verdict(run, jobs, annotations, runs[0]["id"] if runs else run["id"])
    print(("rerun " if rerun else "leave ") + why)


if __name__ == "__main__":
    main()
