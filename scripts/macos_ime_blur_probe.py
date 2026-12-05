#!/usr/bin/env python3
"""Select Apple 2-Set Korean and test composition across focus or caret changes."""
import argparse
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path, help='path to the built native_ime example')
    parser.add_argument('action', choices=('field', 'line', 'canvas', 'tab', 'resign'))
    args = parser.parse_args()
    if platform.system() != 'Darwin':
        parser.error('this probe requires macOS')
    with tempfile.TemporaryDirectory(prefix='zgx-ime-blur-') as stage:
        stage = Path(stage)
        library = stage / 'keys.dylib'
        subprocess.run(['xcrun', 'clang', '-fobjc-arc', '-dynamiclib', '-framework', 'AppKit',
                        '-framework', 'Carbon', str(Path(__file__).with_suffix('.m')),
                        '-o', str(library)], check=True)
        binary = stage / 'native_ime'
        shutil.copy2(args.binary, binary)
        command = [binary]
        if args.action == 'line':
            command.append('--multiline')
        env = dict(os.environ, DYLD_INSERT_LIBRARIES=str(library), ZGX_SECONDS='4',
                   ZGX_IME_PROBE_BLUR=args.action)
        run = subprocess.run(command, env=env, text=True, timeout=30, stdout=subprocess.PIPE,
                             stderr=subprocess.STDOUT)
    before, marker, action_and_after = run.stdout.partition('BEFORE_ACTION marked=true\n')
    action, _, _ = action_and_after.partition('AFTER_ACTION ')
    last_marked = re.findall(r'^PREEDIT first "([^"]+)" ', before, re.M)[-1:]
    key = 'false' if args.action == 'resign' else 'true'
    first = r'한글입력\n가 ' if args.action == 'line' else '한글입력'
    second = '가 ' if args.action == 'field' else ''
    passed = (marker and last_marked == ['력'] and 'COMMIT first "력"' not in before
              and ('BLUR first\n' in action) == (args.action != 'line')
              and ('FOCUS second\n' in action) == (args.action in ('tab', 'field'))
              and f'AFTER_ACTION marked=false key={key}\n' in action_and_after
              and f'FINAL first="{first}" second="{second}"\n' in run.stdout)
    if run.returncode or not passed:
        print(run.stdout, end='')
        return 1
    print('\n'.join(line for line in run.stdout.splitlines()
                    if line.startswith(('FOCUS ', 'BLUR ', 'BEFORE_ACTION ', 'AFTER_ACTION ',
                                        'PREEDIT ', 'COMMIT ', 'FINAL '))))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
