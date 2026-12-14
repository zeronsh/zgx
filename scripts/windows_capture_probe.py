"""What each way of capturing the screen gets of a zgx window, on a red
window behind it: the screen's copy (`BitBlt`, `CAPTUREBLT`), the window's
own (`PrintWindow`, `PW_RENDERFULLCONTENT`), and, with the `windows-capture`
package, Windows.Graphics.Capture of the window and of the monitor (what
screen recorders and sharing use) and DXGI desktop duplication. For each,
how much of the window's client area is the red behind it, black, or drawn.

    python scripts/windows_capture_probe.py target/debug/examples/atspi_text.exe --output DIR
    python scripts/windows_capture_probe.py ... --renderer raster --check

`--renderer` runs the app with `ZGX_RENDERER` (`auto`, the default, is the
raster where the only adapter is a software one, as on CI's runner).
`--check` fails (exit 1) unless every capture made shows the window drawn:
under a twentieth of it the red behind, over half of it neither red nor
black. Before zgx made a raster-drawn window with a surface of its own,
the screen and DXGI duplication showed the red through it (99%) and
`PrintWindow` black: softbuffer's GDI copy had nowhere to land in a window
made for DirectComposition alone (`WS_EX_NOREDIRECTIONBITMAP`).
"""
import argparse
import ctypes
import json
import os
import pathlib
import subprocess
import sys
import threading
import time
from ctypes import wintypes

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import windows_input as win  # noqa: E402

user32 = ctypes.windll.user32
dwmapi = ctypes.windll.dwmapi

BACKDROP = r"""
Add-Type -AssemblyName System.Windows.Forms
$f = New-Object Windows.Forms.Form
$f.Text = 'capture backdrop'
$f.BackColor = [Drawing.Color]::FromArgb(255, 0, 0)
$f.StartPosition = 'Manual'
$f.Location = New-Object Drawing.Point(0, 0)
$f.Size = New-Object Drawing.Size(1200, 900)
$f.ShowDialog() | Out-Null
"""


def tally(width, height, bgra, stride=None):
    """Shares of the pixels that are red (the backdrop), black, and other."""
    stride = stride or width * 4
    red = black = total = 0
    for y in range(0, height, 2):
        row = y * stride
        for x in range(0, width, 2):
            b, g, r = bgra[row + x * 4], bgra[row + x * 4 + 1], bgra[row + x * 4 + 2]
            total += 1
            if r > 200 and g < 50 and b < 50:
                red += 1
            elif r < 16 and g < 16 and b < 16:
                black += 1
    total = max(total, 1)
    return dict(red=round(red / total, 3), black=round(black / total, 3),
                drawn=round((total - red - black) / total, 3))


def crop(width, height, bgra, rect):
    """`rect` (x, y, w, h) of a top-down BGRA image, as (w, h, bytes)."""
    x, y, w, h = rect
    rows = [bgra[(y + r) * width * 4 + x * 4:(y + r) * width * 4 + (x + w) * 4] for r in range(h)]
    return w, h, b"".join(rows)


def wgc(hwnd=None, timeout=10.0):
    """One frame from Windows.Graphics.Capture, of the window or (None) the
    primary monitor: (width, height, BGRA) or an error string."""
    try:
        from windows_capture import WindowsCapture
    except Exception as e:  # noqa: BLE001
        return f"no windows_capture: {e!r}"
    got = {}
    done = threading.Event()
    kwargs = dict(cursor_capture=False, draw_border=False)
    if hwnd:
        kwargs["window_hwnd"] = int(hwnd)
    else:
        kwargs["monitor_index"] = 1
    try:
        capture = WindowsCapture(**kwargs)
    except Exception as e:  # noqa: BLE001
        return f"capture refused: {e!r}"

    @capture.event
    def on_frame_arrived(frame, control):
        # A frame comes as the content changes: the window has drawn and
        # rests, so the first is what shows.
        got["n"] = got.get("n", 0) + 1
        buffer = frame.frame_buffer
        got["frame"] = (frame.width, frame.height, buffer.tobytes(), buffer.strides[0])
        control.stop()
        done.set()

    @capture.event
    def on_closed():
        done.set()

    try:
        control = capture.start_free_threaded()
    except Exception as e:  # noqa: BLE001
        return f"start failed: {e!r}"
    done.wait(timeout)
    try:
        control.stop()
    except Exception:  # noqa: BLE001
        pass
    if "frame" not in got:
        return f"no frame in {timeout}s ({got.get('n', 0)} arrived)"
    width, height, data, stride = got["frame"]
    if stride != width * 4:
        data = b"".join(data[r * stride:r * stride + width * 4] for r in range(height))
    return width, height, data


def duplication():
    try:
        from windows_capture import DxgiDuplicationSession
    except Exception as e:  # noqa: BLE001
        return f"no windows_capture: {e!r}"
    try:
        session = DxgiDuplicationSession()
        frame = None
        for _ in range(30):
            frame = session.acquire_frame(timeout_ms=100) or frame
            if frame is not None:
                break
        if frame is None:
            return "no frame"
        image = frame.to_numpy()
        height, width = image.shape[0], image.shape[1]
        return width, height, image[:, :, :4].tobytes()
    except Exception as e:  # noqa: BLE001
        return f"failed: {e!r}"


def window_facts(hwnd):
    ex = user32.GetWindowLongW(hwnd, -20)
    cloaked = wintypes.DWORD()
    dwmapi.DwmGetWindowAttribute(hwnd, 14, ctypes.byref(cloaked), 4)  # DWMWA_CLOAKED
    rect = wintypes.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(rect))
    return dict(ex_style=hex(ex & 0xFFFFFFFF), no_redirection_bitmap=bool(ex & 0x00200000),
                layered=bool(ex & 0x00080000), cloaked=cloaked.value,
                window_rect=[rect.left, rect.top, rect.right, rect.bottom],
                client=list(win.client_size(hwnd)), client_origin=list(win.to_screen(hwnd, 0, 0)))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary")
    parser.add_argument("--output", type=pathlib.Path, required=True)
    parser.add_argument("--arg", action="append", default=["--smoke-test"])
    parser.add_argument("--renderer", choices=["auto", "raster", "gpu"], default="auto")
    parser.add_argument("--check", action="store_true", help="fail unless every capture shows the window drawn")
    args = parser.parse_args()
    out = args.output
    out.mkdir(parents=True, exist_ok=True)
    backdrop = subprocess.Popen(["powershell", "-NoProfile", "-Command", BACKDROP])
    time.sleep(4)
    env = dict(os.environ, ZGX_PRESENT_LOG="1", ZGX_RENDERER=args.renderer)
    log = open(out / "app-stderr.log", "w", encoding="utf-8")
    app = subprocess.Popen([args.binary, *args.arg], env=env, stdout=log, stderr=subprocess.STDOUT)
    hwnd = None
    # A first launch in a job can take a while (the binary scanned as it loads).
    for _ in range(300):
        found = win.windows_of(app.pid)
        if found:
            hwnd = found[0]
            break
        time.sleep(0.2)
    result = dict(app=str(args.binary), renderer=args.renderer)
    failures = []
    try:
        if not hwnd:
            raise RuntimeError("no window")
        time.sleep(3)
        user32.SetForegroundWindow(hwnd)
        time.sleep(1)
        facts = window_facts(hwnd)
        result["window"] = facts
        cx, cy = facts["client_origin"]
        cw, ch = facts["client"]
        shots = {}
        screen = win.capture_rect(cx, cy, cw, ch)
        shots["screen BitBlt"] = screen
        shots["PrintWindow full content"] = win.capture_window(hwnd)
        shots["WGC window"] = wgc(hwnd)
        monitor = wgc(None)
        shots["WGC monitor"] = monitor if isinstance(monitor, str) else crop(*monitor, (cx, cy, cw, ch))
        dup = duplication()
        shots["DXGI duplication"] = dup if isinstance(dup, str) else crop(*dup, (cx, cy, cw, ch))
        result["captures"] = {}
        for name, shot in shots.items():
            if isinstance(shot, str):
                result["captures"][name] = dict(error=shot)
                continue
            width, height, data = shot
            path = out / (name.replace(" ", "-") + ".png")
            win.save_png((width, height, data), path)
            shares = tally(width, height, data)
            result["captures"][name] = dict(size=[width, height], **shares, png=path.name)
            if shares["red"] > 0.05 or shares["drawn"] < 0.5:
                failures.append(f"{name}: {shares}")
    finally:
        app.kill()
        backdrop.kill()
        log.close()
        (out / "capture.json").write_text(json.dumps(result, indent=1))
        print(json.dumps(result, indent=1))
    if args.check:
        if result.get("error"):
            sys.exit(f"FAIL {result['error']}")
        for failure in failures:
            print(f"FAIL the window isn't drawn in {failure}")
        if failures:
            sys.exit(1)
        print(f"ok: {args.renderer} window drawn in {', '.join(result['captures'])}")


if __name__ == "__main__":
    main()
