#!/usr/bin/env python3
"""zgx talks to IBus over D-Bus on X11, as GTK's IBus module does.

An owned Xvfb, Openbox, session bus and ibus-daemon (ibus-x11 too, for the
XIM a client could fall back to), and `ibus_probe_engine.py` as the engine.
native_ime's first field focused:

- its context has the focus and its content type, as GTK's IBus module
  sends it: an email address whose spelling is checked (`--input-modes
  --content-hints`),
  purpose 6 (email) with the spellcheck hint (before, never the hint);
- its context has the caret's place in the root window's
  pixels (`SetCursorLocation`), where the candidates go: within a
  composition its caret, a converted clause's too, none wide, as GTK's IBus
  module tells it (before, the clause's box, a pixel wide for a caret);
- styling: "abc" composed, all before the engine's cursor (its background),
  draws one thick underline; Left, thick then thin, the thin after;
  Return commits it;
- surrounding text: F8 has the engine read "abc" with the caret at 3, delete
  the character before it and commit "Z": the field is "abZ";
- key order: the engine direct, a burst of keys (letters, Backspace, a
  Ctrl+K shortcut) all through IBus's answers, typed as sent: the field is
  what they type, the shortcut seen once, where it came;
- timeout: ibus-daemon stopped (SIGSTOP), keys typed come through untaken
  after D-Bus's 25 s (GTK's wait), not before, the window answering
  meanwhile;
- idle: the context's thread (`zgx-ibus`) sleeps while nothing happens;
- focus loss: a composition shown in commit mode (F7) goes into the field
  it was typed in as the second field is clicked, as GTK's IBus module
  commits it into its widget (before, IBus committed it as zgx reset the
  context, into the field focus went to).

Before, zgx composed through XIM only, which carries no surrounding text
(and, before #3132, no marks on the preedit).
"""
import argparse
import json
import os
import pathlib
import re
import select
import shutil
import signal
import subprocess
import time

from platform_smoke import private_runtime, stop, wait_for_wm, wait_for_ibus_xim

ENGINE = pathlib.Path(__file__).with_name('ibus_probe_engine.py')


def last_tick(log):
    text = log.read_text()
    return text[text.rfind('MODEL '):]


def underlines(tick):
    return [(float(x), float(w), float(h)) for x, w, h in
            re.findall(r'UNDERLINE first Rect \{ x: ([\d.]+), y: [\d.]+, width: ([\d.]+), height: ([\d.]+) \}', tick)]


def first_text(tick):
    model = re.search(r'MODEL \d+ first=(".*?") second=', tick)
    return json.loads(model[1]) if model else None


def second_text(tick):
    model = re.search(r'MODEL \d+ first=".*?" second=(".*?") focus=', tick)
    return json.loads(model[1]) if model else None


def typed(keys):
    """What `keys` (xdotool key names) type into an empty field."""
    text = ''
    for key in keys:
        if key == 'BackSpace':
            text = text[:-1]
        elif key == 'space':
            text += ' '
        elif len(key) == 1:
            text += key
    return text


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=pathlib.Path)
    parser.add_argument('--output', type=pathlib.Path, required=True)
    args = parser.parse_args()
    for name in ('Xvfb', 'openbox', 'dbus-daemon', 'ibus-daemon', 'ibus', 'xdotool', 'xprop', 'xwininfo'):
        if not shutil.which(name):
            parser.error('Missing executable: ' + name)
    args.output.mkdir(parents=True, exist_ok=True)
    (args.output / 'result.json').unlink(missing_ok=True)
    engine_log = args.output / 'engine.log'
    engine_log.write_text('')
    xvfb = wm = bus = ime = xim = engine = app = None
    with private_runtime('zgx-ibus-') as private:
        env = dict(os.environ, XDG_RUNTIME_DIR=private, XDG_CONFIG_HOME=private + '/config',
                   XDG_CACHE_HOME=private + '/cache', XDG_DATA_HOME=private + '/data',
                   XMODIFIERS='@im=ibus', GTK_IM_MODULE='ibus', WINIT_X11_SCALE_FACTOR='1',
                   LANG='C.UTF-8', ZGX_SECONDS='150')
        for name in ('WAYLAND_DISPLAY', 'IBUS_ADDRESS', 'ZGX_IME', 'QT_IM_MODULE'):
            env.pop(name, None)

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
            memconf = next((path for path in ('/usr/libexec/ibus-memconf', '/usr/lib/ibus/ibus-memconf')
                            if os.access(path, os.X_OK)), None)
            ime = launch('ibus', ['ibus-daemon', '--replace', '--cache=none', '--panel=disable',
                                  '--emoji-extension=disable', '--verbose']
                         + (['--config=' + memconf] if memconf else []), start_new_session=True)
            deadline = time.monotonic() + 15
            while subprocess.run(['ibus', 'address'], env=env, capture_output=True, text=True).stdout.strip() in ('', '(null)'):
                if time.monotonic() > deadline or ime.poll() is not None:
                    raise RuntimeError('ibus-daemon did not start')
                time.sleep(.1)
            xim = launch('ibus-x11', ['/usr/libexec/ibus-x11'], start_new_session=True)
            wait_for_ibus_xim(env)
            engine = subprocess.Popen(['python3', '-I', str(ENGINE), str(engine_log)], env=env,
                                      stdout=subprocess.PIPE, stderr=(args.output / 'engine.err').open('w'), text=True)
            if not select.select([engine.stdout], [], [], 15)[0] or engine.stdout.readline().strip() != 'READY':
                raise RuntimeError('the probe engine did not register')
            deadline = time.monotonic() + 15
            while subprocess.run(['ibus', 'engine'], env=env, capture_output=True, text=True).stdout.strip() != 'zgx-probe':
                subprocess.run(['ibus', 'engine', 'zgx-probe'], env=env, capture_output=True)
                if time.monotonic() > deadline:
                    raise RuntimeError('IBus never took the probe engine')
                time.sleep(.2)

            log = args.output / 'application.log'
            with log.open('w') as output:
                app = subprocess.Popen([str(args.binary.resolve()), '--input-modes', '--content-hints'], env=env,
                                       stdout=output, stderr=output)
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

            def key(*names, delay=40):
                xdo('key', '--clearmodifiers', '--delay', delay, *names)

            def heard(event):
                return [line for line in map(json.loads, engine_log.read_text().splitlines()) if line['event'] == event]
            stages = []

            def wait_for(stage, check, seconds=8):
                deadline = time.monotonic() + seconds
                while True:
                    tick = last_tick(log)
                    if check(tick):
                        stages.append(dict(stage=stage, first=first_text(tick), underlines=underlines(tick)))
                        return tick
                    if time.monotonic() > deadline or app.poll() is not None:
                        raise AssertionError(f'{stage}: first={first_text(tick)!r} underlines {underlines(tick)}')
                    time.sleep(.05)

            xdo('windowactivate', '--sync', window)
            time.sleep(.5)
            focused = len(heard('focus-in'))
            xdo('mousemove', '--window', window, 100, 82, 'click', 1)
            deadline = time.monotonic() + 10
            while len(heard('focus-in')) == focused:
                if time.monotonic() > deadline:
                    raise AssertionError('no input context took the focus at the click')
                time.sleep(.05)
            time.sleep(.3)
            # Its content type, sent before the focus: GtkInputPurpose's
            # email (6) and GtkInputHints' spellcheck (1), not
            # no-spellcheck (2).
            types = heard('content-type')
            if not types or types[-1]['purpose'] != 6 or types[-1]['hints'] & 3 != 1:
                raise AssertionError(f'the field went to IBus as {types[-1:]}, not email with spellcheck')

            # Styling: the engine's background thick, its underline thin.
            key('a', 'b', 'c')
            wait_for('composed', lambda tick: first_text(tick) == '' and len(underlines(tick)) == 1
                     and underlines(tick)[0][2] == 2)
            # The caret's place, in the root window's pixels: in the field,
            # under the window's origin.
            info = subprocess.check_output(['xwininfo', '-id', window], env=env, text=True)
            origin = [int(re.search(rf'Absolute upper-left {axis}:\s+(-?\d+)', info)[1]) for axis in 'XY']
            # The composition's caret, though all before it is the clause
            # it converts (its background), none wide: GTK's. The last frame
            # against the last place IBus heard, once both have "abc" (the
            # wait above holds from "ab" on).
            deadline = time.monotonic() + 3
            while True:
                tick = last_tick(log)
                caret = re.search(r'CARET first Rect \{ x: ([\d.]+), y: ([\d.]+), width: [\d.]+, height: ([\d.]+) \}', tick)
                want = (origin[0] + float(caret[1]), origin[1] + float(caret[2]), float(caret[3]))
                cursors = heard('cursor')
                if cursors and abs(cursors[-1]['y'] - want[1]) <= 2 and abs(cursors[-1]['h'] - want[2]) <= 2 \
                        and abs(cursors[-1]['x'] - want[0]) <= 2 and cursors[-1]['w'] == 0:
                    break
                if time.monotonic() > deadline:
                    raise AssertionError(f'the caret went to IBus as {cursors[-1:]}, not at {want}, none wide')
                time.sleep(.05)
            key('Left')
            lines = underlines(wait_for('left', lambda tick: {h for _, _, h in underlines(tick)} == {1, 2}))
            if not max(x for x, _, h in lines if h == 2) < min(x for x, _, h in lines if h == 1):
                raise AssertionError(f'the thin underline is not after the thick one: {lines}')
            key('Return')
            wait_for('committed', lambda tick: first_text(tick) == 'abc' and not underlines(tick))

            # Surrounding text: read, then edited around the caret.
            key('F8')
            wait_for('reconverted', lambda tick: first_text(tick) == 'abZ')
            said = heard('surrounding')
            if [{k: v for k, v in line.items() if k != 'at'} for line in said[:1]] != [dict(event='surrounding', text='abc', cursor=3, anchor=3)]:
                raise AssertionError(f'the engine read {said}, not "abc" with the caret at 3')

            # Key order: every key through IBus's answer, in the order sent.
            key('F5')
            deadline = time.monotonic() + 5
            while not heard('mode') or not heard('mode')[-1]['direct']:
                if time.monotonic() > deadline:
                    raise AssertionError('the engine never turned direct')
                time.sleep(.05)
            before = list('hello') + ['space'] + list('world') + ['BackSpace', 'BackSpace']
            after = list('ld') + ['space'] + list('and') + ['space'] + list('more') + ['space'] \
                + list('keys') + ['BackSpace'] + list('s') + ['space'] + list('typed') + ['space'] + list('fast') \
                + ['space'] + list('again')
            burst = before + ['ctrl+k'] + after
            key(*burst, delay=1)
            expected = 'abZ' + typed(before) + typed(after)
            wait_for('burst', lambda tick: first_text(tick) == expected, seconds=15)
            shortcuts = re.findall(r'SHORTCUT first after (".*?")\n', log.read_text())
            if [json.loads(s) for s in shortcuts] != ['abZ' + typed(before)]:
                raise AssertionError(f'the shortcut fired {shortcuts}, not once after {"abZ" + typed(before)!r}')

            # Timeout: IBus answering nothing, keys go on after 25 s.
            ticks_before = log.read_text().count('MODEL ')
            os.kill(ime.pid, signal.SIGSTOP)
            try:
                sent = time.monotonic()
                key('x', 'y', 'z')
                held = expected
                while time.monotonic() - sent < 22:
                    if first_text(last_tick(log)) != held:
                        raise AssertionError(f'keys went on {time.monotonic() - sent:.1f} s after IBus stopped: '
                                             f'{first_text(last_tick(log))!r}')
                    time.sleep(.2)
                answering = log.read_text().count('MODEL ') - ticks_before
                if answering < 30:
                    raise AssertionError(f'the window answered {answering} ticks in 22 s while IBus was stopped')
                wait_for('timed out', lambda tick: first_text(tick) == held + 'xyz', seconds=15)
                waited = time.monotonic() - sent
            finally:
                os.kill(ime.pid, signal.SIGCONT)

            # Idle: the context's thread asleep.
            time.sleep(2)
            threads = [task for task in pathlib.Path(f'/proc/{app.pid}/task').iterdir()
                       if (task / 'comm').read_text().strip() == 'zgx-ibus']
            if not threads:
                raise AssertionError('no zgx-ibus thread')

            def switches():
                return sum(int(re.search(r'voluntary_ctxt_switches:\s+(\d+)', (task / 'status').read_text())[1])
                           for task in threads)
            start = switches()
            time.sleep(3)
            woke = switches() - start
            if woke > 1:
                raise AssertionError(f'the idle IBus thread woke {woke} times in 3 s')

            # Focus leaving a composition shown in commit mode: into the
            # field it was typed in, nothing into the one clicked.
            key('F6')
            deadline = time.monotonic() + 5
            while not heard('mode') or heard('mode')[-1].get('direct') is not False:
                if time.monotonic() > deadline:
                    raise AssertionError('the engine never turned back from direct')
                time.sleep(.05)
            key('F7')
            deadline = time.monotonic() + 5
            while not heard('mode') or not heard('mode')[-1].get('commit'):
                if time.monotonic() > deadline:
                    raise AssertionError('the engine never took commit mode')
                time.sleep(.05)
            key('k', 'a')
            wait_for('composing in commit mode', lambda tick: first_text(tick) == held + 'xyz' and underlines(tick))
            second = second_text(last_tick(log))
            xdo('mousemove', '--window', window, 100, 174, 'click', 1)
            # Committed (its spelling marked then, the field's spelling
            # checked: no check of underlines here).
            wait_for('focus left', lambda tick: first_text(tick) == held + 'xyzka')
            # A commit IBus made late would land by now.
            time.sleep(1.5)
            tick = last_tick(log)
            if (first_text(tick), second_text(tick)) != (held + 'xyzka', second):
                raise AssertionError(f'after focus left the fields hold {first_text(tick)!r} and {second_text(tick)!r}, '
                                     f'not {held + "xyzka"!r} and {second!r}')

            subprocess.run(['xdotool', 'windowclose', window], env=env, capture_output=True)
            try:
                app.wait(timeout=15)
            except subprocess.TimeoutExpired:
                pass
            result = dict(result='pass', backend='X11 IBus over D-Bus / probe engine',
                          checks=['the context focused, the caret placed (the composition\'s, none wide)',
                                  'email, spelling checked', 'background thick, underline thin',
                                  'surrounding text read and edited', f'{len(burst)} keys in order, the shortcut once',
                                  f'keys through after IBus stopped ({waited:.1f} s)', 'idle thread asleep',
                                  'a commit-mode composition into its field as focus left'],
                          surrounding=said[0], waited=waited, idle_wakes=woke, stages=stages)
            (args.output / 'result.json').write_text(json.dumps(result, indent=2) + '\n')
            print('PASS: ' + ', '.join(result['checks']))
        finally:
            if ime:
                try:
                    os.kill(ime.pid, signal.SIGCONT)
                except ProcessLookupError:
                    pass
            for process in (app, engine, xim, ime, wm, bus, xvfb):
                stop(process)


if __name__ == '__main__':
    main()
