#!/usr/bin/env python3
"""Fcitx 5 composes over XIM in a zgx window (its on-the-spot style).

Fcitx5 Pinyin as the XIM server of an owned Xvfb with Openbox. The editor
clicked once the window has the focus, zgx allows the input method there and
winit makes the window's input context anew: it has the focus as the window
has, so `fcitx5-remote` switches its input method on and "nihao", then
Space, commits 你好. Before, the new context never had the focus: Fcitx took
the keys as for no context it knew focused, its input method off, and they
typed "nihao".

`--styles`: an X input method's marks on a composition reach the editor (XIM
feedback). Pinyin with the cursor at the preedit's start, as its option has
it, sends what is before its cursor highlighted (`XIMReverse`) and the rest
underlined (`XIMUnderline`): typing "nihao", then Left, the highlighted part
is drawn with the thick underline of the clause being converted and the rest
with the thin one, as GTK's XIM context and Chrome mark them; before, all of
it was one thin line.
"""
import argparse
import json
import os
import pathlib
import re
import select
import shutil
import subprocess
import time

from platform_smoke import private_runtime, stop, wait_for_wm


def last_tick(log):
    """The application log's last frame (from its last `MODEL` line)."""
    text = log.read_text()
    return text[text.rfind('MODEL '):]


def underlines(tick):
    """The first editor's composition underlines in a frame: (x, width, height)."""
    return [(float(x), float(w), float(h)) for x, w, h in
            re.findall(r'UNDERLINE first Rect \{ x: ([\d.]+), y: [\d.]+, width: ([\d.]+), height: ([\d.]+) \}', tick)]


def first_text(tick):
    model = re.search(r'MODEL \d+ first=(".*?") second=', tick)
    return json.loads(model[1]) if model else None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=pathlib.Path)
    parser.add_argument('--output', type=pathlib.Path, required=True)
    parser.add_argument('--styles', action='store_true', help="the composition's marks (XIM feedback)")
    args = parser.parse_args()
    for name in ('Xvfb', 'openbox', 'dbus-daemon', 'fcitx5', 'fcitx5-remote', 'xdotool', 'xprop'):
        if not shutil.which(name):
            parser.error('Missing executable: ' + name)
    args.output.mkdir(parents=True, exist_ok=True)
    (args.output / 'result.json').unlink(missing_ok=True)
    xvfb = wm = bus = ime = app = None
    with private_runtime('zgx-xim-fcitx-') as private:
        env = dict(os.environ, XDG_RUNTIME_DIR=private, XDG_CONFIG_HOME=private + '/config',
                   XDG_CACHE_HOME=private + '/cache', XDG_DATA_HOME=private + '/data',
                   XMODIFIERS='@im=fcitx', WINIT_X11_SCALE_FACTOR='1', LANG='C.UTF-8')
        for name in ('WAYLAND_DISPLAY', 'IBUS_ADDRESS', 'GTK_IM_MODULE', 'QT_IM_MODULE', 'FCITX_DBUS_ADDRESS'):
            env.pop(name, None)
        config = pathlib.Path(private, 'config/fcitx5')
        (config / 'conf').mkdir(parents=True)
        (config / 'profile').write_text(
            '[Groups/0]\nName=Default\nDefault Layout=us\nDefaultIM=pinyin\n\n'
            '[Groups/0/Items/0]\nName=keyboard-us\nLayout=\n\n[Groups/0/Items/1]\nName=pinyin\nLayout=\n\n'
            '[GroupOrder]\n0=Default\n')
        # `--styles`: its cursor at the preedit's start, what is before the
        # pinyin's own cursor highlighted (fcitx5-chinese-addons,
        # `PreeditMode::ComposingPinyin`).
        (config / 'conf/pinyin.conf').write_text(
            'PreeditInApplication=True\n' + ('PreeditCursorPositionAtBeginning=True\n' if args.styles else ''))
        (config / 'conf/xim.conf').write_text('UseOnTheSpot=True\n')

        def launch(name, command, **kwargs):
            with (args.output / (name + '.log')).open('w') as log:
                return subprocess.Popen(command, env=env, stderr=log, stdout=kwargs.pop('stdout', log), **kwargs)
        try:
            xvfb = launch('xvfb', ['Xvfb', '-r', '-noreset', '-displayfd', '1', '-screen', '0', '1024x768x24', '-ac'],
                          stdout=subprocess.PIPE, text=True)
            if not select.select([xvfb.stdout], [], [], 30)[0]:
                raise RuntimeError('Xvfb timeout')
            env['DISPLAY'] = ':' + xvfb.stdout.readline().strip()
            bus = launch('dbus', ['dbus-daemon', '--session', '--nofork', '--print-address=1'],
                         stdout=subprocess.PIPE, text=True, start_new_session=True)
            if not select.select([bus.stdout], [], [], 10)[0]:
                raise RuntimeError('D-Bus timeout')
            env['DBUS_SESSION_BUS_ADDRESS'] = bus.stdout.readline().strip()
            wm = launch('openbox', ['openbox'])
            wait_for_wm(env)
            ime = launch('fcitx', ['fcitx5', '-D', '--disable=wayland,waylandim'], start_new_session=True)
            deadline = time.monotonic() + 20
            while '@server=fcitx' not in subprocess.run(['xprop', '-root', 'XIM_SERVERS'], env=env,
                                                         capture_output=True, text=True).stdout:
                if time.monotonic() > deadline or ime.poll() is not None:
                    raise RuntimeError("Fcitx's XIM server did not register")
                time.sleep(.05)
            log = args.output / 'application.log'
            with log.open('w') as output:
                app = subprocess.Popen([str(args.binary.resolve())], env=env, stdout=output, stderr=output)
            deadline = time.monotonic() + 20
            while True:
                found = subprocess.run(['xdotool', 'search', '--onlyvisible', '--pid', str(app.pid)],
                                       env=env, capture_output=True, text=True)
                if found.returncode == 0 and found.stdout.strip():
                    window = found.stdout.splitlines()[0]
                    break
                if time.monotonic() > deadline or app.poll() is not None:
                    raise RuntimeError('native_ime did not open')
                time.sleep(.05)

            def xdo(*parts):
                return subprocess.check_output(['xdotool', *map(str, parts)], env=env, text=True).strip()
            xdo('windowactivate', '--sync', window)
            time.sleep(.5)
            # The window has the focus: the editor's click makes its input
            # context anew, which must have it too.
            xdo('mousemove', '--window', window, 100, 82, 'click', 1)
            deadline = time.monotonic() + 10
            while 'FOCUS first' not in log.read_text():
                if time.monotonic() > deadline or app.poll() is not None:
                    raise RuntimeError('the first field never took the focus')
                time.sleep(.05)

            def remote(*parts):
                return subprocess.run(['fcitx5-remote', *parts], env=env, capture_output=True, text=True)
            # Pinyin on, in the context Fcitx has focused: the one made for
            # the field, so turned on until it is (`fcitx5-remote` says 2)
            # and stays so, the context made after the focus as the frame
            # runs. Fcitx answers before its Pinyin engine has loaded, and
            # with no context focused says 0.
            deadline = time.monotonic() + 15
            state, steady = '', 0
            while steady < 3:
                if time.monotonic() > deadline:
                    raise AssertionError(f'Pinyin never stayed on in the focused context (fcitx5-remote state {state!r})')
                state = remote().stdout.strip()
                if state == '2':
                    steady += 1
                else:
                    steady = 0
                    if not remote('-s', 'pinyin').returncode:
                        remote('-o')
                time.sleep(.1)
            stages = []

            def wait_for(stage, check):
                deadline = time.monotonic() + 8
                while True:
                    tick = last_tick(log)
                    if check(tick):
                        stages.append(dict(stage=stage, first=first_text(tick), underlines=underlines(tick)))
                        return tick
                    if time.monotonic() > deadline or app.poll() is not None:
                        raise AssertionError(f'{stage}: first={first_text(tick)!r} underlines {underlines(tick)} '
                                             f'(fcitx5-remote state {state!r})')
                    time.sleep(.05)
            xdo('type', '--clearmodifiers', '--delay', 90, 'nihao')
            if args.styles:
                # All of it before the pinyin's cursor: highlighted, one
                # thick line.
                wait_for('typed', lambda tick: underlines(tick) and all(h == 2 for _, _, h in underlines(tick)))
                xdo('key', '--clearmodifiers', 'Left')
                # Its cursor back a letter: the highlighted part thick, the
                # letter after it thin, beside it.
                lines = underlines(wait_for('left', lambda tick: {h for _, _, h in underlines(tick)} == {1, 2}))
                thick = [x for x, _, h in lines if h == 2]
                thin = [x for x, _, h in lines if h == 1]
                if not max(thick) < min(thin):
                    raise AssertionError(f'the thin underline is not after the thick one: {lines}')
                # Its cursor mid-pinyin, Space would convert only what is
                # before it: Escape ends the composition, nothing committed.
                xdo('key', '--clearmodifiers', 'Escape')
                wait_for('cancelled', lambda tick: first_text(tick) == '' and not underlines(tick))
                checks = ['highlighted preedit: the thick underline', 'highlighted then underlined: thick, then thin']
            else:
                # Composing: underlined, nothing yet in the field.
                wait_for('composing', lambda tick: underlines(tick) and first_text(tick) == '')
                xdo('key', '--clearmodifiers', 'space')
                wait_for('committed', lambda tick: first_text(tick) == '你好' and not underlines(tick))
                checks = ['input method on in the context made at the click', 'nihao composed, 你好 committed']
            subprocess.run(['xdotool', 'windowclose', window], env=env, capture_output=True)
            try:
                app.wait(timeout=15)
            except subprocess.TimeoutExpired:
                pass
            result = dict(result='pass', backend='X11 XIM (on the spot) / Fcitx5 Pinyin', checks=checks, stages=stages)
            (args.output / 'result.json').write_text(json.dumps(result, indent=2, ensure_ascii=False) + '\n')
            print('PASS: ' + ', '.join(result['checks']))
        finally:
            for process in (app, ime, wm, bus, xvfb):
                stop(process)


if __name__ == '__main__':
    main()
