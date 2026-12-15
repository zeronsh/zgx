#!/usr/bin/env python3
"""What an input method on Wayland is told of a zgx field, and what it may
do there, as GTK's and Chrome's fields tell it: an input method of the
probe's own (`wayland_input_method.py`, `zwp_input_method_v2` under Sway)
reads the field's text around the caret and why it changed
(`zwp_text_input_v3.set_surrounding_text`, `set_text_change_cause`), its
content type, and deletes around the caret (`delete_surrounding_text`), as
Hangul, m17n and typing-booster engines do.

The native_ime fixture's first field, clicked: active, its purpose normal,
its text empty. "hello" committed: the field holds it, and the input method
is told so (the caret after it, the change its own). Left: the caret moved,
told as another's change. A preedit shows in the field, and the input
method is not answered: the text around the caret is as it was (the
preedit is never in it), and an answer would move the serial past the
preedits it sends next, which wlroots drops (GTK answers it,
`scripts/linux_ime_survey.py`; `wayland-ime-burst` shows the cost). One
byte deleted each side of the caret, then "p" committed: "help", told so.
"""
from sway_host import openbox_command, wait_for_openbox, sway_config
import argparse
import json
import os
import pathlib
import re
import select
import shutil
import subprocess
import sys
import time

from platform_smoke import private_runtime, stop
from wayland_input_method import InputMethod, hints

# zwp_text_input_v3.change_cause.
INPUT_METHOD, OTHER = 0, 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=pathlib.Path)
    parser.add_argument('--output', type=pathlib.Path, required=True)
    args = parser.parse_args()
    for name in ('Xvfb', 'openbox', 'sway', 'xdotool', 'xwininfo'):
        if not shutil.which(name):
            parser.error('Missing executable: ' + name)
    args.output.mkdir(parents=True, exist_ok=True)
    (args.output/'result.json').unlink(missing_ok=True)
    app = compositor = wm = xvfb = None
    result = {}
    with private_runtime('zgx-wayland-ime-state-') as private:
        env = dict(os.environ, XDG_RUNTIME_DIR=private, XDG_CONFIG_HOME=private+'/config',
                   XDG_CACHE_HOME=private+'/cache', XDG_DATA_HOME=private+'/data',
                   WLR_BACKENDS='x11', WLR_X11_OUTPUTS='1', WLR_RENDERER='pixman', LANG='C.UTF-8')
        for name in ('DISPLAY', 'WAYLAND_DISPLAY', 'SWAYSOCK', 'I3SOCK', 'IBUS_ADDRESS', 'XMODIFIERS', 'GTK_IM_MODULE',
                     'QT_IM_MODULE', 'QT_IM_MODULES', 'SDL_IM_MODULE', 'AT_SPI_BUS_ADDRESS', 'FCITX_DBUS_ADDRESS'):
            env.pop(name, None)
        config = pathlib.Path(private, 'sway.conf')
        sway_config(config, 'xwayland disable\nseat seat0 fallback true\noutput * mode 1200x800\ndefault_border none\n'
                            'for_window [title="zgx native IME"] fullscreen enable\n')

        def launch(name, command, process_env=env, **kwargs):
            with (args.output/(name+'.log')).open('w') as log:
                return subprocess.Popen(command, env=process_env, stderr=log, stdout=kwargs.pop('stdout', log), **kwargs)
        try:
            xvfb = launch('xvfb', ['Xvfb', '-r', '-noreset', '-displayfd', '1', '-screen', '0', '1400x1000x24', '-ac'],
                          stdout=subprocess.PIPE, text=True)
            if not select.select([xvfb.stdout], [], [], 30)[0]:
                raise RuntimeError('Xvfb timeout')
            env['DISPLAY'] = ':'+xvfb.stdout.readline().strip()
            wm = launch('openbox', openbox_command(args.output))
            wait_for_openbox(env, args.output, wm)
            compositor = launch('sway', ['sway', '--unsupported-gpu', '--config', str(config)])
            deadline = time.monotonic()+10
            while True:
                sockets = list(pathlib.Path(private).glob('sway-ipc*.sock'))
                displays = [p for p in pathlib.Path(private).glob('wayland-*') if p.suffix != '.lock']
                if sockets and displays:
                    break
                if time.monotonic() > deadline or compositor.poll() is not None:
                    raise RuntimeError('Sway failed')
                time.sleep(.05)
            env.update(WAYLAND_DISPLAY=displays[0].name, SWAYSOCK=str(sockets[0]))
            deadline = time.monotonic()+8
            while True:
                tree = subprocess.check_output(['xwininfo', '-root', '-tree'], env=env, text=True)
                match = re.search(r'(0x[0-9a-f]+) "wlroots - X11-1".*1200x800', tree)
                if match:
                    break
                if time.monotonic() > deadline:
                    raise RuntimeError('Sway host window missing')
                time.sleep(.05)
            window = match.group(1)

            def xdo(*parts):
                subprocess.run(['xdotool', *map(str, parts)], env=env, check=True)
            xdo('windowfocus', '--sync', window)
            im = InputMethod(private, displays[0].name)
            native = dict(env, WAYLAND_DEBUG='1', WINIT_UNIX_BACKEND='wayland')
            native.pop('DISPLAY', None)
            trace = args.output/'application.log'
            with (args.output/'protocol.log').open('w') as protocol, trace.open('w') as log:
                app = subprocess.Popen([str(args.binary.resolve())], env=native, stdout=log, stderr=protocol)
            deadline = time.monotonic()+15
            while 'MODEL ' not in trace.read_text():
                if time.monotonic() > deadline or app.poll() is not None:
                    raise RuntimeError('IME fixture failed')
                time.sleep(.05)

            def first():
                models = re.findall(r'MODEL \d+ first=(".*?") second=', trace.read_text())
                return json.loads(models[-1]) if models else None

            def holds(text, what):
                deadline = time.monotonic()+5
                while first() != text:
                    if time.monotonic() > deadline or app.poll() is not None:
                        raise AssertionError(f'{what}: the field holds {first()!r}, not {text!r}')
                    time.sleep(.05)

            def told(surrounding, cause, what):
                state = im.wait(lambda s: s['surrounding'] == surrounding and s['cause'] == cause, 5,
                                f'{what}: surrounding text {surrounding!r} ({"input method" if cause == INPUT_METHOD else "other"})')
                return state['surrounding']

            xdo('mousemove', '--window', window, 100, 82, 'click', 1)
            state = im.wait(lambda s: s['active'], 5, 'activation on a click in the field')
            hint, purpose = state['content_type'] or (0, None)
            result['content type'] = {'purpose': purpose, 'hints': hints(hint)}
            if purpose != 'normal':
                raise AssertionError(f'the field\'s purpose is {purpose!r}, not normal')
            result['activated'] = told(('', 0, 0), OTHER, 'activated')

            im.commit_string('hello')
            holds('hello', 'committed')
            result['committed'] = told(('hello', 5, 5), INPUT_METHOD, 'committed')

            xdo('key', '--clearmodifiers', 'Left')
            result['caret moved'] = told(('hello', 4, 4), OTHER, 'the caret moved left')

            told_before = len(im.history)
            im.preedit('zz', 2, 2)
            deadline = time.monotonic()+5
            while not re.search(r'DISPLAY first "hellzzo"', trace.read_text()):
                if time.monotonic() > deadline:
                    raise AssertionError('the preedit never showed in the field')
                time.sleep(.05)
            time.sleep(.5)
            told_since = [(state['surrounding'], state['cause']) for state in im.history[told_before:]]
            if any(surrounding != ('hello', 4, 4) for surrounding, _ in told_since):
                raise AssertionError(f'the preedit reached the surrounding text: {told_since!r}')
            if any(cause == INPUT_METHOD for _, cause in told_since):
                raise AssertionError(f'the preedit was answered, moving the serial past the input '
                                     f'method\'s next updates: {told_since!r}')
            result['while composing'] = {'told': told_since, 'surrounding': im.state['surrounding']}
            im.preedit('')

            im.delete_surrounding(1, 1)
            holds('hel', 'a byte deleted each side of the caret')
            im.commit_string('p')
            holds('help', 'committed after deleting')
            result['deleted and committed'] = told(('help', 4, 4), INPUT_METHOD, 'deleted and committed')
            result['passed'] = True
        finally:
            (args.output/'result.json').write_text(json.dumps(result, indent=2, ensure_ascii=False))
            for process in (app, compositor, wm, xvfb):
                if process is not None:
                    stop(process)
    print(json.dumps(result, ensure_ascii=False))
    return 0 if result.get('passed') else 1


if __name__ == '__main__':
    sys.exit(main())
