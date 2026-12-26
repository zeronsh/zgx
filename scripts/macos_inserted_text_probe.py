#!/usr/bin/env python3
"""What an input method inserts on macOS with nothing composed: a key types
the text inserted for it (Pinyin's "\u3002" for the "." key), a replacement
range corrects the text there, and text inserted without a key is committed.

    python3 scripts/macos_inserted_text_probe.py [--target-dir DIR]

Builds the inserted_text_probe example and runs it (see its header): it posts
AppKit events to its own window and makes an input method's calls itself.
Nothing reaches the user's pointer, keyboard, input sources or pasteboard,
and it needs no focus, so it runs on a locked screen too. A real input
method's own choices are not checked.

It is launched as a direct child, from /tmp, with a clean environment. If a
system dialog appears, stop and report it; never click it. macOS only.
"""
import argparse
import os
import pathlib
import platform
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
CASES = ('PLAIN', 'STOP', 'DIGIT_STOP', 'ELLIPSIS', 'REPLACED', 'COMPOSED', 'ENDED', 'NO_KEY')


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--target-dir', default=os.environ.get('CARGO_TARGET_DIR', str(ROOT / 'target')))
    args = parser.parse_args()
    if platform.system() != 'Darwin':
        print('macOS only')
        return 2
    env = dict(os.environ, CARGO_TARGET_DIR=args.target_dir)
    subprocess.run(['cargo', 'build', '-q', '-p', 'zgx-desktop', '--example', 'inserted_text_probe', '--locked'],
                   cwd=ROOT, env=env, check=True)
    with tempfile.TemporaryDirectory(prefix='zgx-inserted-text-') as stage:
        binary = pathlib.Path(stage) / 'inserted_text_probe'
        shutil.copy2(pathlib.Path(args.target_dir) / 'debug/examples/inserted_text_probe', binary)
        clean = {key: os.environ[key] for key in ('HOME', 'TMPDIR') if key in os.environ}
        clean['PATH'] = '/usr/bin:/bin'
        out = subprocess.run([str(binary)], cwd='/tmp', env=clean, capture_output=True, text=True,
                             timeout=90).stdout
    print(out, end='')
    lines = out.splitlines()
    passed = [case for case in CASES if any(line.startswith(f'ok   {case} ') for line in lines)]
    if len(passed) != len(CASES) or 'not asked' in out:
        print(f'inserted_text_probe: {len(CASES) - len(passed)} of {len(CASES)} failed', file=sys.stderr)
        return 1
    print(f'inserted_text_probe: {len(passed)} of {len(CASES)} passed')
    return 0


if __name__ == '__main__':
    sys.exit(main())
