#!/usr/bin/env python3
"""The licences of everything a built library holds, as one Markdown file.

A release archive of a library (bindings/odin/build.sh --archive) carries the
code of every crate linked into it, and most of their licences ask that their
notice go with it. This lists each crate compiled into the package for this
machine's platform (normal dependencies only: build scripts and proc macros
run at build time and are not in the library), its licence expression, and
the text of the licence files it ships. A crate that ships none gets the
standard text of each licence its expression names, from scripts/licenses/
(SPDX's, the MIT notice's copyright holders being the crate's authors), as
cargo-about gives it; a licence with no text there fails, to be added.

    scripts/third_party_notices.py -p zgx-c --features audio > THIRD-PARTY.md
"""

import argparse
import json
import pathlib
import re
import subprocess
import sys

NAMES = ("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT", "UNLICENSE")
TEXTS = pathlib.Path(__file__).resolve().parent / "licenses"


def host_triple():
    out = subprocess.run(["rustc", "-vV"], capture_output=True, text=True, check=True).stdout
    return next(line.split(": ", 1)[1] for line in out.splitlines() if line.startswith("host: "))


def linked(metadata, root_name):
    """Packages reached from `root_name` by normal dependencies, root first."""
    packages = {p["id"]: p for p in metadata["packages"]}
    nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}
    root = next(p["id"] for p in metadata["packages"] if p["name"] == root_name and p["id"] in nodes)
    seen, order, todo = {root}, [], [root]
    while todo:
        id_ = todo.pop()
        order.append(packages[id_])
        for dep in nodes[id_]["deps"]:
            if not any(k["kind"] is None for k in dep["dep_kinds"]):
                continue
            target = packages[dep["pkg"]]
            if any("proc-macro" in t["kind"] for t in target["targets"]):
                continue
            if dep["pkg"] not in seen:
                seen.add(dep["pkg"])
                todo.append(dep["pkg"])
    return order


def licence_files(package, workspace):
    """A package's licence files; a workspace crate's are the workspace's."""
    folder = pathlib.Path(package["manifest_path"]).parent
    if package["source"] is None and not any(folder.glob("LICEN[CS]E*")):
        folder = pathlib.Path(workspace)
    files = []
    if package.get("license_file"):
        files.append(folder / package["license_file"])
    for path in sorted(folder.iterdir()):
        if path.is_file() and path.name.upper().startswith(NAMES) and path not in files:
            files.append(path)
    return files


def standard_texts(package):
    """(name, text) of each licence a crate's expression names, from SPDX."""
    expression = package.get("license") or ""
    ids = [i for i in re.split(r"[\s()/]+", expression) if i and i not in ("OR", "AND", "WITH")]
    if not ids:
        raise SystemExit(f"{package['name']} {package['version']}: no licence expression and no licence file")
    holders = ", ".join(package.get("authors") or []) or f"the {package['name']} authors"
    texts = []
    for id_ in dict.fromkeys(ids):
        path = TEXTS / f"{id_}.txt"
        if not path.is_file():
            raise SystemExit(f"{package['name']} {package['version']}: no text for {id_}; add SPDX's to {TEXTS}")
        text = path.read_text(encoding="utf-8").rstrip()
        if id_ == "MIT":
            text = text.replace("<year> <copyright holders>", holders)
        texts.append((f"{id_} (standard text)", text))
    return texts


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("-p", "--package", required=True)
    parser.add_argument("--manifest-path")
    parser.add_argument("--target", help="target triple (default: this machine's)")
    parser.add_argument("--features", default="", help="the package's features built in, by commas")
    args = parser.parse_args()

    command = ["cargo", "metadata", "--format-version", "1", "--locked"]
    command += ["--filter-platform", args.target or host_triple()]
    if args.manifest_path:
        command += ["--manifest-path", args.manifest_path]
    features = [f"{args.package}/{f}" for f in args.features.split(",") if f]
    if features:
        command += ["--features", ",".join(features)]
    metadata = json.loads(subprocess.run(command, capture_output=True, text=True, check=True).stdout)
    packages = sorted(linked(metadata, args.package), key=lambda p: (p["name"], p["version"]))
    workspace = metadata["workspace_root"]

    out = [
        f"# Third-party notices for {args.package}",
        "",
        f"The library holds the code of these {len(packages)} crates; each one's",
        "licence and the licence files it ships follow.",
        "",
    ]
    for p in packages:
        out += [f"## {p['name']} {p['version']}", ""]
        out.append(f"Licence: {p.get('license') or 'see below'}")
        if p.get("repository"):
            out.append(f"Source: {p['repository']}")
        out.append("")
        files = licence_files(p, workspace)
        texts = [(f.name, f.read_text(encoding="utf-8", errors="replace").rstrip()) for f in files]
        if not texts:
            out += ["The crate ships no licence file: the standard text of each licence it names follows.", ""]
            texts = standard_texts(p)
        for name, text in texts:
            out += [f"### {name}", "", "```text", text, "```", ""]
    # UTF-8 whatever the console's encoding: Windows' is cp1252, and crates'
    # authors and notices aren't all ASCII.
    sys.stdout.buffer.write("\n".join(out).encode("utf-8"))
    return 0


if __name__ == "__main__":
    sys.exit(main())
