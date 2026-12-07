#!/usr/bin/env python3
"""PROOF EXPERIMENT (never merged): serial and at-once gate runs of one commit
against itself count the same. Args: the proof directory, holding
<mode>-<i>.json and outs/<mode>-<i>/ for mode serial and at-once."""
import json, pathlib, sys, hashlib, collections

d = pathlib.Path(sys.argv[1])
runs = sorted(p.stem for p in d.glob('*.json'))
data = {r: json.loads((d / f'{r}.json').read_text()) for r in runs}
ref = runs[0]
print('runs:', ', '.join(runs))
scenes = [row[0] for row in data[ref]['rows']]
bad = 0
for i, name in enumerate(scenes):
    vals = {r: tuple(json.dumps(x) for x in data[r]['rows'][i][1:]) for r in runs}
    allocs = {r: json.dumps(data[r]['allocated'][i]) if data[r]['allocated'] else '' for r in runs}
    prints = {r: json.dumps(data[r]['printed'][i]) if data[r]['printed'] else '' for r in runs}
    same = len(set(vals.values())) == 1
    sa, sp = len(set(allocs.values())) == 1, len(set(prints.values())) == 1
    row = data[ref]['rows'][i]
    print(f"{'SAME  ' if same else 'DIFFER'} {name:24} before {row[1]} after {row[2]} deltas {row[4]}"
          f"  allocs {'same' if sa else 'DIFFER'}  output {'same' if sp else 'DIFFER'}")
    if not same:
        bad += 1
        for r in runs:
            print(f'         {r}: {vals[r]}')
    if not sa:
        for r in runs:
            print(f'         allocs {r}: {allocs[r]}')
# Every count's function file, across every run.
files = collections.defaultdict(dict)
for r in runs:
    for f in (d / 'outs' / r).iterdir():
        # Drop the `cmd:` line (paths are equal anyway) and keep the rest.
        files[f.name][r] = hashlib.sha256(f.read_bytes()).hexdigest()[:16]
differ = [n for n, h in files.items() if len(set(h.values())) != 1 or len(h) != len(runs)]
print(f'function files: {len(files)} counts, each in {len(runs)} runs; {len(files) - len(differ)} identical, {len(differ)} differ')
for n in differ:
    print('  DIFFER', n, files[n])
print(f'PROOF rows: {len(scenes) - bad} identical, {bad} differ')
sys.exit(1 if bad or differ else 0)
