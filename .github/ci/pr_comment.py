#!/usr/bin/env python3
"""Posts a pull request comment, or edits this token's last one there: what
`gh pr comment N --edit-last --create-if-none --body-file F` does, in the
standard library alone (ci.yml's `perf` job runs in a python image without gh).

    GITHUB_TOKEN=… GITHUB_REPOSITORY=owner/repo pr_comment.py <number> <body file>
"""

from __future__ import annotations

import json
import os
import sys
import urllib.request

API = "https://api.github.com"
# The login GITHUB_TOKEN comments as.
ACTIONS_BOT = "github-actions[bot]"


def last_own(comments: list[dict], login: str = ACTIONS_BOT) -> dict | None:
    """The newest of `comments` (oldest first, as the API lists them) by `login`."""
    return next((c for c in reversed(comments) if (c.get("user") or {}).get("login") == login), None)


def call(method: str, url: str, token: str, body: dict | None = None):
    request = urllib.request.Request(url, method=method, data=json.dumps(body).encode() if body is not None else None)
    request.add_header("Authorization", f"Bearer {token}")
    request.add_header("Accept", "application/vnd.github+json")
    request.add_header("User-Agent", "zgx-ci")
    with urllib.request.urlopen(request, timeout=30) as response:
        return json.load(response), response.headers.get("Link", "")


def comments(repo: str, number: int, token: str) -> list[dict]:
    out, page = [], 1
    while True:
        batch, link = call("GET", f"{API}/repos/{repo}/issues/{number}/comments?per_page=100&page={page}", token)
        out += batch
        if 'rel="next"' not in link:
            return out
        page += 1


def main() -> int:
    number, path = int(sys.argv[1]), sys.argv[2]
    repo, token = os.environ["GITHUB_REPOSITORY"], os.environ["GITHUB_TOKEN"]
    body = open(path, encoding="utf-8").read()
    mine = last_own(comments(repo, number, token))
    if mine:
        call("PATCH", f"{API}/repos/{repo}/issues/comments/{mine['id']}", token, {"body": body})
        print(f"edited {mine['html_url']}")
    else:
        made, _ = call("POST", f"{API}/repos/{repo}/issues/{number}/comments", token, {"body": body})
        print(f"commented {made['html_url']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
