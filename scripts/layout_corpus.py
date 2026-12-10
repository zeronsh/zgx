#!/usr/bin/env python3
"""Layout corpus: every box of every case, zgx against headless Chrome.

    cargo run -p zgx-gpu --example layout_corpus -- DIR [prefix]
    python3 scripts/layout_corpus.py --chrome <chrome-headless-shell> DIR

Lists each box whose x, y, width or height differs by more than 0.01 px,
by case, and a summary.
"""
import argparse
import html
import json
import re
import subprocess
import sys

TOLERANCE = 0.01


def chrome_boxes(chrome, page):
    dom = subprocess.run(
        [chrome, "--headless", "--disable-gpu", "--window-size=800,600", "--dump-dom", f"file://{page}"],
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    found = re.search(r'<pre id="out">(.*?)</pre>', dom, re.S)
    if not found:
        sys.exit("no measurements in Chrome's page")
    return json.loads(html.unescape(found.group(1)))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--chrome", required=True)
    parser.add_argument("dir")
    args = parser.parse_args()
    zgx = json.load(open(f"{args.dir}/zgx.json"))
    chrome = chrome_boxes(args.chrome, f"{args.dir}/corpus.html")
    cases = off_cases = boxes = off_boxes = 0
    report = {}
    for case, ours in zgx.items():
        cases += 1
        theirs = chrome.get(case, {})
        rows = []
        for id_, box in ours.items():
            boxes += 1
            ref = theirs.get(id_)
            if ref is None:
                rows.append(f"  {id_}: missing in Chrome")
                continue
            delta = [b - r for b, r in zip(box, ref)]
            if any(abs(d) > TOLERANCE for d in delta):
                fmt = lambda v: "[" + ", ".join(f"{x:.2f}" for x in v) + "]"
                rows.append(f"  {id_}: zgx {fmt(box)}  chrome {fmt(ref)}")
        if rows:
            off_cases += 1
            off_boxes += len(rows)
            report[case] = rows
            print(case)
            print("\n".join(rows))
    print(f"\n{off_cases}/{cases} cases off, {off_boxes}/{boxes} boxes (x, y, w, h > {TOLERANCE} px)")
    json.dump({k: v for k, v in report.items()}, open(f"{args.dir}/mismatches.json", "w"), indent=1)


if __name__ == "__main__":
    main()
