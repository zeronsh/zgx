#!/usr/bin/env python3
"""Each C function Odin's package declares (bindings/odin/zgx's `foreign`
blocks) is defined by a page's zgx-c library (`bindings/odin/build.sh
--web`), or is a gap bindings/odin/web/not-in-a-page.txt lists with why:
an app calling one would fail to link or start in a page.

    python3 scripts/odin_web_exports.py <out>/zgx/js-wasm32/static/libzgx_c.o

`NM` names an llvm-nm that reads wasm objects (wasi-sdk's), else the
one on PATH."""

import os
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent


def declared() -> set[str]:
    """`zgx_*` procs declared inside `foreign lib {…}` blocks."""
    names = set()
    for path in sorted((ROOT / "bindings/odin/zgx").glob("*.odin")):
        inside = False
        for line in path.read_text().splitlines():
            if re.match(r"\s*foreign lib\s*\{", line):
                inside = True
            elif inside and re.match(r"\}", line):
                inside = False
            elif inside and (m := re.match(r"\s*(zgx_\w+)\s*::\s*proc", line)):
                names.add(m.group(1))
    return names


def defined(archive: str) -> set[str]:
    nm = os.environ.get("NM", "llvm-nm")
    out = subprocess.run([nm, "--defined-only", "-j", archive], capture_output=True, text=True, check=True).stdout
    return {s for s in out.split() if s.startswith("zgx_")}


def gaps() -> list[tuple[str, str]]:
    listed = []
    for line in (ROOT / "bindings/odin/web/not-in-a-page.txt").read_text().splitlines():
        if line.strip() and not line.startswith("#"):
            prefix, _, why = line.partition(" ")
            listed.append((prefix, why.strip()))
    return listed


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    odin, page, listed = declared(), defined(sys.argv[1]), gaps()
    problems = []
    if len(odin) < 300:
        problems.append(f"only {len(odin)} C functions found declared: the scan is broken")
    for prefix, why in listed:
        if not why:
            problems.append(f"not-in-a-page.txt: {prefix} gives no reason")
        if defined_too := sorted(n for n in page if n.startswith(prefix)):
            problems.append(f"not-in-a-page.txt: {prefix} matches {defined_too[0]}, which a page has: narrow or drop it")
        if not any(n.startswith(prefix) for n in odin - page):
            problems.append(f"not-in-a-page.txt: {prefix} matches nothing missing: drop it")
    for name in sorted(odin - page):
        if not any(name.startswith(prefix) for prefix, _ in listed):
            problems.append(f"{name}: declared by Odin's package, not in a page's library, not listed")
    for p in problems:
        print(f"odin_web_exports: {p}")
    print(f"odin_web_exports: {len(odin & page)} of {len(odin)} declared functions in a page's library, "
          f"{len(odin - page)} listed as gaps")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
