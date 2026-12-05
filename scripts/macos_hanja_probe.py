#!/usr/bin/env python3
"""Select Apple 2-Set Korean, then verify Option+Return in zgx text editors."""
import argparse
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path, help='path to the built native_ime example')
    args = parser.parse_args()
    if platform.system() != 'Darwin':
        parser.error('this probe requires macOS')
    with tempfile.TemporaryDirectory(prefix='zgx-hanja-') as stage:
        stage = Path(stage)
        library = stage / 'keys.dylib'
        subprocess.run(['xcrun', 'clang', '-fobjc-arc', '-dynamiclib', '-framework', 'AppKit',
                        '-framework', 'Carbon', str(Path(__file__).with_suffix('.m')),
                        '-o', str(library)], check=True)
        binary = stage / 'native_ime'
        shutil.copy2(args.binary, binary)
        for mode, multiline in (('active', False), ('active', True), ('committed', False),
                                ('selected', False), ('cancel', False)):
            command = [binary, '--startup-focus']
            if multiline:
                command.append('--multiline')
            env = dict(os.environ, DYLD_INSERT_LIBRARIES=str(library), ZGX_SECONDS='3',
                       ZGX_HANJA_PROBE=mode)
            run = subprocess.run(command, env=env, text=True, timeout=30, stdout=subprocess.PIPE,
                                 stderr=subprocess.STDOUT)
            label = f"{mode}, {'multiline' if multiline else 'single-line'}"
            prefix = r'\n' if multiline else ''
            expected = prefix + ('한' if mode == 'cancel' else '韓')
            before, candidate, after = run.stdout.partition(
                f'HANJA_CANDIDATE {int(multiline)} 1 韓\n')
            passed = (candidate and f'first="{prefix}한" second=""' in before
                      and f'FINAL first="{expected}" second=""\n' in after)
            if run.returncode or not passed:
                print(f'FAIL {label}\n{run.stdout}', end='')
                return 1
            print(f'PASS {label}: {expected}', flush=True)
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
