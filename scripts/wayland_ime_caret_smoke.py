#!/usr/bin/env python3
"""Where a zgx field on Wayland tells an input method its caret is, at a
fractional scale and as its text input is enabled: the input method places
its candidate window by it (`zwp_text_input_v3.set_cursor_rectangle`,
surface-local logical pixels).

Sway at scale 1.5 runs the native_ime fixture, and an input method of the
probe's own (`wayland_input_method.py`). Its field, typed into before the
input method starts (Sway lets a text input in only while one runs): as it
starts, the text input enters and is enabled, which resets what an input
method knows, and is told the caret's rectangle again, or candidates open
at the window's corner until the caret moves. The rectangle encloses the
caret's area as zgx computes it (`ime area` in the present log): the left
and top rounded down, the right and bottom up, as Chrome's
`ToEnclosingRect` gives; rounding each, as winit did, put the candidates
over the caret's last fraction of a pixel. So after Left, and after the
keyboard goes to another workspace and back (zgx turns the input method
off and on).

`--popup`: the fixture, a floating window at scale 1, opens a popover to
its left with a field it focuses, past the window's left edge (an
`xdg_popup`; keys stay the window's). Typed into, its caret is told where
it is, left of the surface: negative, where winit had clamped it to the
window's edge.
"""
from sway_host import openbox_command, wait_for_openbox, sway_config
import argparse
import json
import math
import os
import pathlib
import re
import select
import shutil
import subprocess
import sys
import time

from platform_smoke import private_runtime, stop
from wayland_input_method import InputMethod

AREA = re.compile(r'PRESENT [\d.]+ ime area Rect \{ x: (\S+), y: (\S+), width: (\S+), height: (\S+) \}')
RECT = re.compile(r'zwp_text_input_v3#\d+\.set_cursor_rectangle\((-?\d+), (-?\d+), (-?\d+), (-?\d+)\)')


def enclosing(x, y, width, height):
    """The whole logical pixels enclosing zgx's area, a caret none wide (as
    zgx-desktop sends it, as GTK does), within a thousandth of a pixel."""
    width = 0 if width <= 1 else width
    left, top = math.floor(x + 1e-3), math.floor(y + 1e-3)
    right, bottom = math.ceil(x + width - 1e-3), math.ceil(y + height - 1e-3)
    return (left, top, right - left, bottom - top)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=pathlib.Path)
    parser.add_argument('--output', type=pathlib.Path, required=True)
    parser.add_argument('--popup', action='store_true', help='a field in a popover past the window')
    args = parser.parse_args()
    scale = 1 if args.popup else 1.5
    for name in ('Xvfb', 'openbox', 'sway', 'swaymsg', 'xdotool', 'xwininfo'):
        if not shutil.which(name):
            parser.error('Missing executable: ' + name)
    args.output.mkdir(parents=True, exist_ok=True)
    (args.output/'result.json').unlink(missing_ok=True)
    app = compositor = wm = xvfb = None
    result = {'scale': scale}
    with private_runtime('zgx-wayland-ime-caret-') as private:
        env = dict(os.environ, XDG_RUNTIME_DIR=private, XDG_CONFIG_HOME=private+'/config',
                   XDG_CACHE_HOME=private+'/cache', XDG_DATA_HOME=private+'/data',
                   WLR_BACKENDS='x11', WLR_X11_OUTPUTS='1', WLR_RENDERER='pixman', LANG='C.UTF-8')
        for name in ('DISPLAY', 'WAYLAND_DISPLAY', 'SWAYSOCK', 'I3SOCK', 'IBUS_ADDRESS', 'XMODIFIERS', 'GTK_IM_MODULE',
                     'QT_IM_MODULE', 'QT_IM_MODULES', 'SDL_IM_MODULE', 'AT_SPI_BUS_ADDRESS', 'FCITX_DBUS_ADDRESS'):
            env.pop(name, None)
        config = pathlib.Path(private, 'sway.conf')
        place = 'floating enable, move position 450 200' if args.popup else 'fullscreen enable'
        sway_config(config, f'xwayland disable\nseat seat0 fallback true\noutput * mode 1200x800 scale {scale}\n'
                            f'default_border none\nfor_window [title="zgx native IME"] {place}\n')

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

            def sway(command):
                subprocess.run(['swaymsg', command], env=env, check=True, stdout=subprocess.DEVNULL)
            xdo('windowfocus', '--sync', window)
            native = dict(env, WAYLAND_DEBUG='1', WINIT_UNIX_BACKEND='wayland', ZGX_PRESENT_LOG='1')
            native.pop('DISPLAY', None)
            trace = args.output/'application.log'
            protocol = args.output/'protocol.log'
            if args.popup:
                im = InputMethod(private, displays[0].name)
            with protocol.open('w') as log_protocol, trace.open('w') as log:
                app = subprocess.Popen([str(args.binary.resolve())] + (['--popup'] if args.popup else []),
                                       env=native, stdout=log, stderr=log_protocol)
            deadline = time.monotonic()+15
            while 'MODEL ' not in trace.read_text():
                if time.monotonic() > deadline or app.poll() is not None:
                    raise RuntimeError('IME fixture failed')
                time.sleep(.05)
            preferred = re.findall(r'wp_fractional_scale_v1#\d+\.preferred_scale\((\d+)\)', protocol.read_text())
            result['preferred scale'] = int(preferred[-1]) / 120 if preferred else None

            def told(what, since=None):
                """The last area zgx computed and the rectangle the text
                input was told after it (after `since` in the log, if
                given), once that encloses it."""
                deadline = time.monotonic()+5
                while True:
                    log = protocol.read_text(errors='replace')
                    if since is not None:
                        at = log.rfind(since)
                        log = log[at:] if at >= 0 else ''
                    areas = list(AREA.finditer(log))
                    area = tuple(map(float, areas[-1].groups())) if areas else None
                    rects = RECT.findall(log[areas[-1].start():] if areas else log)
                    rect = tuple(map(int, rects[-1])) if rects else None
                    if area is not None and rect == enclosing(*area):
                        return {'area': area, 'told': rect}
                    if time.monotonic() > deadline or app.poll() is not None:
                        raise AssertionError(f'{what}: zgx\'s area {area}, the text input told {rect}, '
                                             f'not {enclosing(*area) if area else None}')
                    time.sleep(.05)

            def told_since_enable(what):
                """The rectangle told after the text input's last enable:
                the area's, as it is now."""
                time.sleep(1)
                log = protocol.read_text(errors='replace')
                areas = AREA.findall(log)
                area = tuple(map(float, areas[-1])) if areas else None
                rects = RECT.findall(log[log.rfind('.enable()'):])
                rect = tuple(map(int, rects[0])) if rects else None
                if area is None or rect != enclosing(*area):
                    raise AssertionError(f'{what}: the text input was told {rect} after its enable, '
                                         f'not {enclosing(*area) if area else None} (zgx\'s area {area})')
                return {'area': area, 'told': rect}

            if args.popup:
                # The popover's field focused, left of the window.
                deadline = time.monotonic()+8
                while not any(float(x) < 0 for x, *_ in AREA.findall(protocol.read_text(errors='replace'))):
                    if time.monotonic() > deadline or app.poll() is not None:
                        raise AssertionError('the popover\'s field never had the caret left of the window')
                    time.sleep(.05)
                xdo('type', '--delay', '40', 'hi')
                deadline = time.monotonic()+5
                while 'POPUP "hi"' not in trace.read_text():
                    if time.monotonic() > deadline:
                        raise AssertionError('the typing never reached the popover\'s field')
                    time.sleep(.05)
                result['popup'] = told('typed into the popover\'s field')
                if result['popup']['area'][0] >= 0:
                    raise AssertionError(f'the caret\'s area {result["popup"]["area"]} is in the window')
                result['passed'] = True
            else:
                # The first field, at (100, 82) in the window's logical pixels,
                # typed into before any input method runs: Sway lets no text
                # input in then. The input method starting, the text input
                # enters and is enabled, and must be told where the caret is.
                xdo('mousemove', '--window', window, int(100*scale), int(82*scale), 'click', 1)
                xdo('type', '--delay', '40', 'hello world')
                deadline = time.monotonic()+5
                while 'first="hello world"' not in trace.read_text():
                    if time.monotonic() > deadline:
                        raise AssertionError('the typing never reached the field')
                    time.sleep(.05)
                im = InputMethod(private, displays[0].name)
                im.wait(lambda state: state['active'], 5, 'activation as the input method started')
                result['input method started'] = told_since_enable('the input method started')

                # The caret moved: at a fraction of a pixel, told enclosed.
                xdo('key', '--clearmodifiers', 'Left')
                result['caret moved'] = told('the caret moved left')
                if result['caret moved']['area'] == result['input method started']['area']:
                    raise AssertionError('the caret never moved')
                if all(float(v).is_integer() for v in result['caret moved']['area']):
                    raise AssertionError(f'the caret\'s area {result["caret moved"]["area"]} is whole pixels: '
                                         'nothing measured')

                # The keyboard to an empty workspace and back: the text input is
                # disabled, and enabled again.
                disables = protocol.read_text(errors='replace').count('.disable()')
                sway('workspace 2')
                deadline = time.monotonic()+5
                while protocol.read_text(errors='replace').count('.disable()') <= disables:
                    if time.monotonic() > deadline:
                        raise AssertionError('the text input was never disabled on another workspace')
                    time.sleep(.05)
                enables = protocol.read_text(errors='replace').count('.enable()')
                sway('workspace 1')
                deadline = time.monotonic()+5
                while protocol.read_text(errors='replace').count('.enable()') <= enables:
                    if time.monotonic() > deadline:
                        raise AssertionError('the text input was never enabled again')
                    time.sleep(.05)
                result['refocused'] = told_since_enable('the window refocused')
                result['passed'] = True
        finally:
            (args.output/'result.json').write_text(json.dumps(result, indent=2))
            for process in (app, compositor, wm, xvfb):
                if process is not None:
                    stop(process)
    print(json.dumps(result))
    return 0 if result.get('passed') else 1


if __name__ == '__main__':
    sys.exit(main())
