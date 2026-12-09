"""Readiness for the owned nested Sway X11 output used by Linux probes."""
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
