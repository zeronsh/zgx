"""Readiness for the owned nested Sway X11 output used by Linux probes."""
import io
import pathlib
import re
import shlex
import subprocess
import time


def wait_for_sway_host(env, output, process, timeout=10):
    """Wait for the actual host window; sockets alone do not prove it exists."""
    deadline = time.monotonic() + timeout
    while True:
        try:
            result = subprocess.run(['xwininfo', '-root', '-tree'], env=env,
                                    capture_output=True, text=True, timeout=3)
        except (OSError, subprocess.TimeoutExpired) as error:
            (output / 'sway-host-query.log').write_text(f'{type(error).__name__}: {error}\n')
            raise
        (output / 'sway-host-tree.log').write_text(result.stdout)
        (output / 'sway-host-query.log').write_text(
            f'exit_code={result.returncode}\n' + result.stderr)
        status = process.poll()
        if status is not None:
            raise RuntimeError(f'Sway exited with {status}; inspect sway.log and sway-host-tree.log')
        if result.returncode:
            raise RuntimeError('xwininfo failed; inspect sway-host-query.log')
        match = re.search(r'(0x[0-9a-fA-F]+) "wlroots - X11-1"', result.stdout)
        if match:
            return match.group(1)
        if time.monotonic() >= deadline:
            raise RuntimeError('Sway host window did not appear; inspect sway.log and sway-host-tree.log')
        time.sleep(.05)


def wait_for_sway_frame(env, output, size, timeout=10):
    """Wait for the nested Sway's first frame at `size` (its config's
    `output * mode`) on the X server, before any client shows: its host
    window that size and its far corner Sway's background, as its first is.
    Returns the host window.

    wlroots' X11 backend opens its window at 1024x768 and the mode resizes
    it. On a loaded runner (about 1 start in 12 beside perf's builds) the
    window and `get_outputs` took the new size while Sway kept drawing
    1024x768 frames and presenting none: the X server showed its 1024x768
    black and the window's own white past it, for as long as was waited,
    and grim's screencopy gave that frame laid out 1200 pixels a row (black
    below row 655). The same mode again changes nothing; another mode and
    back, or the output off and on, makes Sway draw at its size."""
    from PIL import Image
    width, height = size
    runtime = pathlib.Path(env['XDG_RUNTIME_DIR'])
    deadline = time.monotonic() + timeout
    window = sock = None
    while window is None or sock is None:
        tree = subprocess.run(['xwininfo', '-root', '-tree'], env=env, capture_output=True, text=True,
                              timeout=5).stdout
        found = re.search(r'(0x[0-9a-fA-F]+) "wlroots - X11-1"', tree)
        # With no window manager its title goes unset (no EWMH atoms):
        # then it is the root's one big child.
        children = re.findall(r'^ {5}(0x[0-9a-fA-F]+) .*?(\d+)x(\d+)\+', tree, re.M)
        big = [child for child, w, h in children if int(w) * int(h) >= 640 * 480]
        window = found.group(1) if found else (big[0] if len(big) == 1 else None)
        sock = next(iter(runtime.glob('sway-ipc*.sock')), None)
        if time.monotonic() > deadline:
            raise RuntimeError('Sway host window or socket missing; inspect sway.log')
        time.sleep(.05)

    def shown():
        info = subprocess.run(['xwininfo', '-id', window], env=env, capture_output=True, text=True,
                              timeout=5).stdout
        shot = subprocess.run(['import', '-window', window, 'png:-'], env=env, capture_output=True,
                              timeout=10).stdout
        try:
            image = Image.open(io.BytesIO(shot)).convert('RGB')
        except OSError:
            return None
        return (re.search(r'Width: (\d+)', info).group(1), re.search(r'Height: (\d+)', info).group(1),
                image.getpixel((4, 4)), image.getpixel((image.width - 5, image.height - 5)))

    def drawn(seconds):
        until, state = time.monotonic() + seconds, None
        while time.monotonic() < until:
            state = shown()
            if state and state[:2] == (str(width), str(height)) and state[2] == state[3]:
                return True
            time.sleep(.1)
        with (output / 'sway-frame.log').open('a') as log:
            log.write(f'{time.monotonic():.2f} not drawn at {width}x{height}: {state}\n')
        return False

    msg = lambda *command: subprocess.run(['swaymsg', '-s', str(sock), *command], env=env,
                                          capture_output=True, timeout=10)
    other = '1024x768' if (width, height) != (1024, 768) else '800x600'
    for remedy in ([], [['output', '*', 'mode', other], ['output', '*', 'mode', f'{width}x{height}']],
                   [['output', '*', 'disable'], ['output', '*', 'enable']]):
        for command in remedy:
            msg(*command)
            time.sleep(.2)
        if drawn(max(3, deadline - time.monotonic()) if not remedy else 3):
            return window
    raise RuntimeError(f'Sway drew no frame at {width}x{height}; inspect sway-frame.log')


def openbox_command(output):
    """Openbox, telling `wait_for_openbox` when it is running: it runs its
    `--startup` command once it listens for events and has managed the
    windows already there."""
    marker = (output / 'openbox-running').resolve()
    marker.unlink(missing_ok=True)
    return ['openbox', '--startup', 'touch ' + shlex.quote(str(marker))]


def wait_for_openbox(env, output, process, timeout=10):
    """Require EWMH/UTF8 title atoms before wlroots interns existing atoms,
    and Openbox running (`openbox_command`): it sets those atoms early in its
    startup, and a window mapped before it listens for events could stay
    unmapped. Openbox's startup read the MapRequest into its own event queue
    (obt/xqueue.c), and its main loop asks only Xlib whether an event is
    pending (`platform_smoke.keep_awake`): Sway's host window stayed
    1024x768 and unmapped (Sway host window missing), until any other event
    woke Openbox."""
    running = output / 'openbox-running'
    deadline = time.monotonic() + timeout
    while True:
        try:
            root = subprocess.run(['xprop', '-root', '_NET_SUPPORTING_WM_CHECK'],
                                  env=env, capture_output=True, text=True, timeout=3)
            owner = re.search(r'window id # (0x[0-9a-fA-F]+)', root.stdout)
            detail = None
            if root.returncode == 0 and owner:
                detail = subprocess.run(['xprop', '-id', owner.group(1), '_NET_WM_NAME'],
                                        env=env, capture_output=True, text=True, timeout=3)
        except (OSError, subprocess.TimeoutExpired) as error:
            (output / 'openbox-readiness.log').write_text(f'{type(error).__name__}: {error}\n')
            raise
        (output / 'openbox-readiness.log').write_text(
            f'root_exit={root.returncode}\n{root.stdout}{root.stderr}'
            + (f'owner_exit={detail.returncode}\n{detail.stdout}{detail.stderr}' if detail else ''))
        status = process.poll()
        if status is not None:
            raise RuntimeError(f'Openbox exited with {status}; inspect openbox.log')
        titled = (detail and detail.returncode == 0
                  and re.search(r'_NET_WM_NAME\(UTF8_STRING\) = "Openbox"', detail.stdout))
        if titled and running.exists():
            return
        if time.monotonic() >= deadline:
            if titled:
                raise RuntimeError('Openbox never ran its startup command (started with openbox_command?); inspect openbox.log')
            raise RuntimeError('Openbox EWMH title properties unavailable; inspect openbox-readiness.log')
        time.sleep(.05)


# An owned Sway repeats no key. A key's release can reach it late on a loaded
# runner, and then the client, or an input method's keyboard grab (Fcitx
# repeats keys itself), repeated the key: "nihao" composed 您好.
KEYBOARD = "input type:keyboard repeat_rate 0\n"


def sway_config(path, text):
    """Write an owned Sway's config: `text`, with keys that don't repeat."""
    path.write_text(text + KEYBOARD)
