#!/usr/bin/env python3
"""Whether one chunk of a streamed Markdown reply costs the same however
long the reply has grown: `md_chunk_bench` counted whole under callgrind at
100, 200, 400 and 800 sections, once with 9 chunks and once with 27, a
chunk's cost the difference over 18 (what fills the reply and tears the
window down is in both, so it drops out; `--toggle-collect` on the chunks'
function went on counting the teardown).

The verdict is on zgx's own instructions: the program's, less the C
library's (glibc's malloc and free) and Luau's memory manager and collector
(allocation, free, sweep and mark). Those move from run to run with the
heap's layout and the collector's pace: one tree read 1.11x and then 0.96x
whole, with zgx's own functions identical in every run. Exits 1 when a
chunk at the longest reply costs more than FLAT times one at the shortest
(`--report` only prints). Linux, with valgrind (CI's `perf` job);
`tests/md_chunk_flat.rs` splits a chunk by phase.

    python3 scripts/perf/flat_chunks.py [--report] [--markdown FILE]
"""
import argparse
import collections
import concurrent.futures
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

SIZES = [100, 200, 400, 800]
CHUNKS = (9, 27)
FLAT = 1.25
ROOT = pathlib.Path(__file__).resolve().parents[2]
BENCH = 'md_chunk_bench'
# Where a chunk counted nothing, of one of its runs: the objects it counted
# (most first) and the last lines the bench and valgrind printed.
OBJECTS = 6
SAID = 12
# Luau's memory manager and collector, by function (it is linked into the
# program), and mimalloc's, were it the program's allocator.
NOT_OWN = re.compile(
    r'^(luaC_|luaM_|luaH_free|luaF_free|luaU_freeudata|luaS_free|luaE_free|sweep|propagatemark|'
    r'reallymarkobject|markudata|markroot|deletegco|freeblock|newblock|newpage|freepage|gcstep|'
    r'singlestep|atomic\(|clearkeys|clearvalues|shrinkbuffers|mi_|_mi_)')


def build(target):
    subprocess.run(
        ['cargo', 'build', '--release', '--locked', '-q', '-p', 'zgx-script', '--example', BENCH],
        cwd=ROOT, check=True, env={**os.environ, 'CARGO_TARGET_DIR': str(target)})
    return target / 'release' / 'examples' / BENCH


def counts(out, objects=None):
    """The whole program's instructions and zgx's own, from a callgrind
    output: each function's own cost (`fn=` then its cost lines, a call's
    inclusive cost, the line after `calls=`, skipped), by object.
    `objects`, a Counter, gets each object's instructions."""
    names = collections.defaultdict(dict)
    kinds = {'ob': 'ob', 'cob': 'ob', 'fn': 'fn', 'cfn': 'fn'}
    ob = fn = ''
    whole = own = 0
    mine = False
    after_call = False
    for line in out.read_text().splitlines():
        if after_call:
            after_call = False
            continue
        if not line:
            continue
        if line[0].isdigit() or line[0] in '+-*':
            parts = line.split()
            if len(parts) > 1:
                cost = int(parts[1])
                whole += cost
                if mine:
                    own += cost
                if objects is not None:
                    objects[ob] += cost
            continue
        key, _, rest = line.partition('=')
        if key in kinds:
            # `(id) name` names an id; `(id)` alone uses it again.
            table = names[kinds[key]]
            match = re.match(r'\((\d+)\)\s*(.*)', rest)
            name = rest
            if match:
                name = table.setdefault(match[1], match[2]) if match[2] else table.get(match[1], '')
            if key == 'ob':
                ob = name
            elif key == 'fn':
                fn = re.sub(r"'\d+$", '', name)
            if key in ('ob', 'fn'):
                mine = ob.endswith('/' + BENCH) and not NOT_OWN.match(fn)
        elif key == 'calls':
            after_call = True
    if whole == 0:
        raise SystemExit(f'no costs in {out}')
    return whole, own


def total(binary, sections, chunks, scratch):
    out = scratch / f'md-chunk-{sections}-{chunks}.out'
    env = {**os.environ, 'SECTIONS': str(sections), 'CHUNKS': str(chunks), 'ZGX_GATE': '1', 'ZGX_ASSISTIVE': '0'}
    command = ['valgrind', '--tool=callgrind', f'--callgrind-out-file={out}', str(binary)]
    if shutil.which('setarch'):
        command = ['setarch', '-R', *command]
    run = subprocess.run(command, env=env, check=True, capture_output=True, text=True)
    objects = collections.Counter()
    whole, own = counts(out, objects)
    keep(out, objects, run.stdout + run.stderr)
    return whole, own


def keep(out, objects, said):
    """Keep, for `uncounted` should a chunk count nothing, what the run
    that wrote callgrind output `out` counted (`objects`, by object) and
    the last lines it printed (`said`: the bench's and valgrind's)."""
    named = [f'{cost:,} {ob or "(no object)"}' for ob, cost in objects.most_common(OBJECTS)]
    said = said.strip().splitlines()[-SAID:]
    diagnosis(out).write_text('\n'.join(['objects:', *named, 'said:', *said]) + '\n')


def diagnosis(out):
    """Where `keep` keeps what a run saw."""
    return out.with_suffix('.why')


def per_chunk(binary, sections, scratch):
    """A chunk's (whole, own) instructions at `sections`."""
    few, many = CHUNKS
    a, b = total(binary, sections, few, scratch), total(binary, sections, many, scratch)
    return tuple((y - x) // (many - few) for x, y in zip(a, b))


def measure_all(binary, scratch, jobs=1, runs=None):
    """Run all `(sections, chunks)` pairs, up to `jobs` in parallel (largest
    first so the slowest callgrind run starts immediately), returning
    `(whole, own)` per-chunk tuples in `SIZES` order. `runs`, a dict, gets
    each run's `(whole, own)` by `(sections, chunks)`."""
    few, many = CHUNKS
    tasks = [(s, c) for s in reversed(SIZES) for c in (many, few)]
    jobs = max(1, min(jobs, len(tasks)))
    if jobs == 1:
        raw = {task: total(binary, task[0], task[1], scratch) for task in tasks}
    else:
        with concurrent.futures.ThreadPoolExecutor(max_workers=jobs) as pool:
            futures = {task: pool.submit(total, binary, task[0], task[1], scratch) for task in tasks}
            raw = {task: fut.result() for task, fut in futures.items()}
    if runs is not None:
        runs.update(raw)
    return [tuple((y - x) // (many - few) for x, y in zip(raw[(s, few)], raw[(s, many)])) for s in SIZES]


def uncounted(own, runs, scratch=None, binary=None):
    """What `main` says when a chunk counted nothing of zgx's own (or less):
    each size's per-chunk cost and the runs it came from; and, of a run that
    counted none, or else of the first size whose chunk did (`scratch`:
    where `total` kept them), the objects it counted and what the bench
    printed, the bench's object being the one ending `/BENCH` (`binary`, as
    built)."""
    lines = ["A streamed Markdown chunk wasn't counted: zgx's own instructions per chunk "
             + ', '.join(f'{c:,} at {s}' for s, c in zip(SIZES, own)) + '.', '',
             '| sections | chunks | whole | own |', '|---|---|---|---|']
    for (sections, chunks), (whole, mine) in sorted(runs.items()):
        lines.append(f'| {sections} | {chunks} | {whole:,} | {mine:,} |')
    none = [run for run, (_, mine) in sorted(runs.items()) if mine <= 0]
    if binary is not None:
        lines += ['', f'Own instructions are those of an object ending `/{BENCH}`, not matching '
                  f'`NOT_OWN`: the bench, as built, is `{binary}`'
                  + (f' ({pathlib.Path(binary).stat().st_size:,} bytes).' if pathlib.Path(binary).exists()
                     else ', which is not there.')]
    first = next((s for s, c in zip(SIZES, own) if c <= 0), SIZES[0])
    shown = none[:1] or [(first, CHUNKS[0])]
    for sections, chunks in shown if scratch is not None else []:
        why = diagnosis(pathlib.Path(scratch) / f'md-chunk-{sections}-{chunks}.out')
        if why.exists():
            lines += ['', f'{sections} sections, {chunks} chunks:', '```',
                      why.read_text().rstrip(), '```']
    return '\n'.join(lines)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--report', action='store_true', help='print, never fail')
    parser.add_argument('--markdown', type=pathlib.Path, help='append the table here too')
    parser.add_argument(
        '--jobs',
        type=int,
        default=int(os.environ.get('ZGX_GATE_JOBS', '0')) or min(len(SIZES) * len(CHUNKS), os.cpu_count() or 1),
        help='parallel callgrind jobs (default: ZGX_GATE_JOBS or CPU count, capped at 8)',
    )
    args = parser.parse_args()
    target = pathlib.Path(os.environ.get('ZGX_GATE_TARGET', ROOT / 'target' / 'flat-chunks'))
    binary = build(target)
    runs = {}
    with tempfile.TemporaryDirectory() as scratch:
        chunks = measure_all(binary, pathlib.Path(scratch), jobs=args.jobs, runs=runs)
        whole, own = [c[0] for c in chunks], [c[1] for c in chunks]
        # A chunk that costs nothing of zgx's own wasn't counted: say which
        # runs, and what one that counted none saw, rather than divide by it.
        text = uncounted(own, runs, scratch, binary) if min(own) <= 0 else None
    if text is not None:
        print(text)
        if args.markdown:
            with args.markdown.open('a') as summary:
                summary.write('### Streamed Markdown, per chunk\n\n' + text + '\n')
        sys.exit(0 if args.report else 1)
    growth = own[-1] / own[0]
    lines = ['| sections | ' + ' | '.join(str(s) for s in SIZES) + ' |',
             '|---|' + '---|' * len(SIZES),
             "| zgx's own instructions per chunk | " + ' | '.join(f'{c:,}' for c in own) + ' |',
             "| the whole program's (with malloc and Luau's collector) | "
             + ' | '.join(f'{c:,}' for c in whole) + ' |',
             '',
             f"A chunk at {SIZES[-1]} sections costs {growth:.2f}x one at {SIZES[0]} in zgx's own "
             f"instructions (flat: at most {FLAT}x); the whole program's, {whole[-1] / whole[0]:.2f}x."]
    text = '\n'.join(lines)
    print(text)
    if args.markdown:
        # Appended: a job's summary holds other steps' too.
        with args.markdown.open('a') as summary:
            summary.write('### Streamed Markdown, per chunk\n\n' + text + '\n')
    if growth > FLAT and not args.report:
        sys.exit(1)


if __name__ == '__main__':
    main()
