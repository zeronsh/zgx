#!/usr/bin/env python3
"""A mouse wheel's scroll on Windows, zgx against Win32 and WinUI 3, as each
moves over time: the wheel turned by SendInput (a notch is 120, as a
wheel's is) over each app's window, which prints where its list is as it
moves (`SCROLL`, performance-counter seconds and pixels):

- zgx: the `scroll_feel` example (its offset);
- listbox: a Win32 ListBox of 400 rows 40 pixels tall (this script with
  `--listbox`), its top row's offset each time it changes;
- winui: WinUI 3's ScrollViewer over the same rows
  (`scroll_probe/winui_ref`, its offset each frame it moves).

Each turns five notches 600 ms apart, then ten 40 ms apart, from the top of
its list. WinUI's ScrollViewer, measured on the runner (`--sweep`: window
heights 500 and 800, 1, 3 and 6 lines a notch), scrolls 5% of its view a
line a notch, eased out over about 250 ms; `--check` fails unless zgx's
notch does the same (`WINUI`). Per app (medians over rounds) it prints the system's lines a
notch (SPI_GETWHEELSCROLLLINES), a notch's step, ten notches' steps in a
burst, how long a notch takes to settle (its first and last frames' times
from the notch) and its frames.

    cargo build --release -p zgx-desktop --example scroll_feel
    msbuild scripts/scroll_probe/winui_ref/WinUIRef.csproj -restore -p:Configuration=Release -p:Platform=x64
    python scripts/windows_scroll_feel.py --zgx target/release/examples/scroll_feel.exe --winui <WinUIRef.exe>
"""
import argparse
import ctypes
import ctypes.wintypes as wt
import json
import statistics
import subprocess
import sys
import threading
import time

user32 = ctypes.WinDLL("user32", use_last_error=True)
kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
user32.DefWindowProcW.argtypes = [wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM]
user32.DefWindowProcW.restype = ctypes.c_ssize_t
user32.SendMessageW.argtypes = [wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM]
user32.SendMessageW.restype = ctypes.c_ssize_t
user32.CreateWindowExW.restype = wt.HWND
user32.CreateWindowExW.argtypes = [wt.DWORD, wt.LPCWSTR, wt.LPCWSTR, wt.DWORD, ctypes.c_int, ctypes.c_int,
                                   ctypes.c_int, ctypes.c_int, wt.HWND, wt.HMENU, wt.HINSTANCE, wt.LPVOID]
user32.FindWindowW.restype = wt.HWND

WNDPROC = ctypes.WINFUNCTYPE(ctypes.c_ssize_t, wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM)


class WNDCLASSW(ctypes.Structure):
    _fields_ = [("style", wt.UINT), ("lpfnWndProc", WNDPROC), ("cbClsExtra", ctypes.c_int),
                ("cbWndExtra", ctypes.c_int), ("hInstance", wt.HINSTANCE), ("hIcon", wt.HICON),
                ("hCursor", wt.HANDLE), ("hbrBackground", wt.HBRUSH), ("lpszMenuName", wt.LPCWSTR),
                ("lpszClassName", wt.LPCWSTR)]


class MOUSEINPUT(ctypes.Structure):
    _fields_ = [("dx", wt.LONG), ("dy", wt.LONG), ("mouseData", wt.DWORD), ("dwFlags", wt.DWORD),
                ("time", wt.DWORD), ("dwExtraInfo", ctypes.c_size_t)]


class INPUT(ctypes.Structure):
    class _U(ctypes.Union):
        _fields_ = [("mi", MOUSEINPUT), ("pad", ctypes.c_byte * 32)]
    _fields_ = [("type", wt.DWORD), ("u", _U)]


LB_ADDSTRING, LB_SETITEMHEIGHT, LB_GETTOPINDEX = 0x0180, 0x01A0, 0x018E
WM_DESTROY, WM_TIMER = 0x0002, 0x0113
MOUSEEVENTF_WHEEL, INPUT_MOUSE = 0x0800, 0
SPI_GETWHEELSCROLLLINES, SPI_SETWHEELSCROLLLINES = 0x0068, 0x0069


def listbox():
    """The Win32 reference: a ListBox of 400 rows 40 pixels tall filling a
    600 by 500 window, its top row's offset printed as it changes (polled
    each millisecond on its own thread: a ListBox draws a notch's rows at
    once, with nothing between)."""
    hinst = kernel32.GetModuleHandleW(None)

    @WNDPROC
    def proc(hwnd, msg, wparam, lparam):
        if msg == WM_DESTROY:
            user32.PostQuitMessage(0)
            return 0
        return user32.DefWindowProcW(hwnd, msg, wparam, lparam)

    cls = WNDCLASSW(lpfnWndProc=proc, hInstance=hinst, lpszClassName="ScrollFeelRef",
                    hbrBackground=ctypes.c_void_p(6))
    user32.RegisterClassW(ctypes.byref(cls))
    top = user32.CreateWindowExW(0, "ScrollFeelRef", "scroll-feel", 0x10CF0000, 0, 0, 600, 500, None, None,
                                 hinst, None)
    rect = wt.RECT()
    user32.GetClientRect(top, ctypes.byref(rect))
    # LBS_NOINTEGRALHEIGHT | WS_VSCROLL | WS_CHILD | WS_VISIBLE
    box = user32.CreateWindowExW(0, "LISTBOX", None, 0x0100 | 0x00200000 | 0x40000000 | 0x10000000, 0, 0,
                                 rect.right, rect.bottom, top, None, hinst, None)
    user32.SendMessageW(box, LB_SETITEMHEIGHT, 0, 40)
    for i in range(400):
        user32.SendMessageW(box, LB_ADDSTRING, 0, ctypes.cast(ctypes.c_wchar_p(f"Row {i}"), ctypes.c_void_p).value)
    user32.ShowWindow(top, 5)
    user32.SetFocus(box)

    def watch():
        last = None
        while True:
            row = user32.SendMessageW(box, LB_GETTOPINDEX, 0, 0)
            if row != last:
                last = row
                print(f"SCROLL {time.perf_counter():.6f} {row * 40:.3f}", flush=True)
            time.sleep(.001)

    print("ready", flush=True)
    threading.Thread(target=watch, daemon=True).start()
    msg = wt.MSG()
    while user32.GetMessageW(ctypes.byref(msg), None, 0, 0) > 0:
        user32.TranslateMessage(ctypes.byref(msg))
        user32.DispatchMessageW(ctypes.byref(msg))


def notch(clicks=-1):
    i = INPUT(type=INPUT_MOUSE)
    i.u.mi = MOUSEINPUT(0, 0, ctypes.c_uint32(120 * clicks).value, MOUSEEVENTF_WHEEL, 0, 0)
    user32.SendInput(1, ctypes.byref(i), ctypes.sizeof(INPUT))


def run(command, rounds_out):
    app = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    lines = []
    threading.Thread(target=lambda: lines.extend(app.stdout), daemon=True).start()
    try:
        deadline = time.monotonic() + 30
        hwnd = None
        while time.monotonic() < deadline and not hwnd:
            hwnd = user32.FindWindowW(None, "scroll-feel")
            time.sleep(.2)
        if not hwnd:
            return None, f"no window (exit {app.poll()}): " + "".join(lines[-20:])
        time.sleep(2)
        rect = wt.RECT()
        user32.GetWindowRect(hwnd, ctypes.byref(rect))
        user32.SetForegroundWindow(hwnd)
        user32.SetCursorPos((rect.left + rect.right) // 2, (rect.top + rect.bottom) // 2)
        time.sleep(.5)
        start = time.perf_counter()
        times = []
        for k in range(15):
            due = start + (k * .6 if k < 5 else 3.5 + (k - 5) * .04)
            while time.perf_counter() < due:
                time.sleep(.0005)
            times.append(time.perf_counter() - start)
            notch()
        time.sleep(2)
        rows = [(float(f[1]) - start, float(f[2])) for f in (l.split() for l in list(lines))
                if len(f) == 3 and f[0] == "SCROLL"]
        before = [o for t, o in rows if t < 0]
        first = before[-1] if before else 0.
        points = [(t, o - first) for t, o in rows if t >= 0]
        viewport = next((f[1] for f in (l.split() for l in list(lines)) if len(f) == 2 and f[0] == "VIEWPORT"), "?")
        return (points, times, viewport), None
    finally:
        app.kill()


def measures(points, times):
    steps, settles, frames = [], [], []
    for i, n in enumerate(times):
        until = times[i + 1] if i + 1 < len(times) else n + .6
        within = [(t, o) for t, o in points if n <= t < until]
        before = next((o for t, o in reversed(points) if t < n), 0.)
        if within:
            steps.append(within[-1][1] - before)
            settles.append(((within[0][0] - n) * 1e3, (within[-1][0] - n) * 1e3))
            frames.append(len(within))
    single = settles[:5]
    return {
        "first_step": steps[0] if steps else 0.,
        "burst_steps": sum(steps[5:]),
        "first_frame_ms": statistics.median(s[0] for s in single) if single else -1.,
        "settled_ms": statistics.median(s[1] for s in single) if single else -1.,
        "frames_a_notch": statistics.median(frames[:5]) if frames else 0,
    }


def main():
    if "--listbox" in sys.argv:
        listbox()
        return 0
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--zgx", required=True)
    parser.add_argument("--winui")
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--check", action="store_true",
                        help="zgx alone, failing unless its notch steps and eases as WinUI's (`WINUI`)")
    parser.add_argument("--sweep", action="store_true",
                        help="then WinUI alone at window heights 500 and 800, at 3, 1 and 6 lines a notch")
    args = parser.parse_args()
    if args.sweep:
        sweep(args)
        return 0
    if args.check:
        return check(args)
    return compare(args)


def sweep(args):
    if args.winui:
        for wheel in (3, 1, 6):
            user32.SystemParametersInfoW(SPI_SETWHEELSCROLLLINES, wheel, None, 2)
            for height in (500, 800):
                got, error = run([args.winui, str(height)], None)
                if error:
                    print(f"sweep lines {wheel} height {height}: {error}", flush=True)
                    continue
                points, times, viewport = got
                m = measures(points, times)
                print(f"sweep lines {wheel} height {height} viewport {viewport}: "
                      f"{json.dumps({k: round(v, 1) for k, v in m.items()})}", flush=True)
                print(f"  first notch's frames: {[(round(t * 1e3, 1), o) for t, o in points if t < .4]}", flush=True)
        user32.SystemParametersInfoW(SPI_SETWHEELSCROLLLINES, 3, None, 2)


# WinUI 3's ScrollViewer on the runner (scripts/scroll_probe/winui_ref), at 3
# lines a notch: a notch scrolls 5% of its view a line (69 in a 461-pixel
# view), eased out over about 250 ms. zgx's window is 500 tall: 75 a notch.
WINUI = {"share_a_line": .05, "settled_ms": (200., 300.), "frames_a_notch": 8}


def check(args):
    """zgx's wheel as WinUI's: a notch steps 5% of its 500-pixel view a line,
    ten notches ten steps, and each eases over 200-300 ms in 8 frames or
    more, never back."""
    lines = wt.UINT()
    user32.SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, ctypes.byref(lines), 0)
    got, error = run([args.zgx], None)
    if error:
        print(f"scroll feel: {error}")
        return 1
    points, times, _ = got
    m = measures(points, times)
    print(f"zgx at {lines.value} lines a notch: {json.dumps({k: round(v, 1) for k, v in m.items()})}")
    failed = verdict(m, points, lines.value)
    if failed:
        print("scroll feel: " + "; ".join(failed))
        return 1
    print("scroll feel: zgx's wheel steps and eases as WinUI's")
    return 0


def verdict(m, points, lines):
    """What in zgx's measures `m` (and frames, `points`) is not WinUI's."""
    step = round(500 * WINUI["share_a_line"] * lines)
    failed = []
    if abs(m["first_step"] - step) > 1:
        failed.append(f"a notch stepped {m['first_step']:.0f}, WinUI's {step}")
    if abs(m["burst_steps"] - 10 * step) > 2:
        failed.append(f"ten notches stepped {m['burst_steps']:.0f}, WinUI's {10 * step}")
    low, high = WINUI["settled_ms"]
    if not low <= m["settled_ms"] <= high:
        failed.append(f"a notch settled in {m['settled_ms']:.0f} ms, WinUI's in about 250")
    if m["frames_a_notch"] < WINUI["frames_a_notch"]:
        failed.append(f"a notch drew {m['frames_a_notch']} frames: not eased")
    back = [b for (_, a), (_, b) in zip(points, points[1:]) if b < a - .01]
    if back:
        failed.append(f"stepped back {len(back)} times")
    return failed


def compare(args):
    lines = wt.UINT()
    user32.SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, ctypes.byref(lines), 0)
    print(f"wheel lines a notch: {lines.value}")
    apps = {"zgx": [args.zgx], "listbox": [sys.executable, __file__, "--listbox"]}
    if args.winui:
        apps["winui"] = [args.winui]
    results = {}
    for r in range(args.rounds):
        for name, command in apps.items():
            got, error = run(command, None)
            if error:
                print(f"round {r} {name}: {error}", flush=True)
                continue
            points, times, _ = got
            m = measures(points, times)
            if name == "zgx":
                failed = verdict(m, points, lines.value)
                print(f"round {r} zgx against WinUI: {'; '.join(failed) or 'as WinUI'}", flush=True)
            print(f"round {r} {name}: {json.dumps({k: round(v, 1) for k, v in m.items()})}", flush=True)
            print(f"  first notch's frames: {[(round(t * 1e3, 1), o) for t, o in points if t < .3]}", flush=True)
            results.setdefault(name, []).append(m)
    for name, runs in results.items():
        row = {k: statistics.median(m[k] for m in runs) for k in runs[0]}
        print(f"{name:<8}" + "  ".join(f"{k} {v:.1f}" for k, v in row.items()))
    return 0


if __name__ == "__main__":
    sys.exit(main())
