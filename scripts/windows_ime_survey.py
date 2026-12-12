#!/usr/bin/env python3
"""Survey what a real input method does in an app's text fields: zgx's
`atspi_text` example, Win32's EDIT (WinForms' TextBox) or WPF's TextBox, the
same fields and texts as `windows_uia_survey.py`'s. The Microsoft Japanese
IME and Microsoft Pinyin, through whichever path each app takes (zgx's and
WPF's the Text Services Framework, the EDIT IMM32 over it).

  windows_ime_survey.py --app zgx --binary target/debug/examples/atspi_text.exe --ime japanese --output out/zgx-ja
  windows_ime_survey.py --app win32 --ime japanese --output out/win32-ja
  windows_ime_survey.py --compare out/zgx-ja/ime.json out/win32-ja/ime.json out/wpf-ja/ime.json

In the entry and the text view, from a caret placed inside the text, it
opens the input method and presses real keys (SendInput): romaji or pinyin,
the caret moved inside the composition, conversion and the candidate list,
a commit, then another composition cancelled with Escape. After each key it
records UI Automation's events (TextEdit's composition events through its
COM client, the rest through the managed one), the field's text, selection
and their boxes, the system caret, the input method's open and conversion
state, and its candidate windows; at the keys that matter, a screenshot
around the field. Opens windows and changes the user's input methods: run it
on CI's runner (.github/workflows/ime-survey-windows.yml), not a desktop in
use."""
import argparse
import ctypes
import json
import pathlib
import subprocess
import sys
import threading
import time
from ctypes import wintypes

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import windows_uia_survey as uia_survey  # noqa: E402

FIELDS = ("Survey entry", "Survey text view")
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)

# Per input method: its language, conversion mode once open, and the keys.
# Each step is (label, keys, screenshot?). Japanese converts with Space and
# commits with Enter; Up after the list opens goes back to the first
# candidate, so what is committed (and learned) is the same in every app.
# Pinyin's candidates show as it composes; a digit takes one. Escape cancels.
IMES = {
    "japanese": dict(language=0x0411, conversion=0x9, steps=[
        *[(f"type {c}", [c], c == "o") for c in "nihongo"],
        ("left in the composition", ["left"], True),
        ("right in the composition", ["right"], False),
        ("space converts", ["space"], True),
        ("space lists candidates", ["space"], True),
        ("up to the first candidate", ["up"], False),
        ("enter commits", ["enter"], True),
        *[(f"type {c}", [c], c == "a" and i == 3) for i, c in enumerate("kana")],
        ("escape", ["escape"], True),
        ("escape again", ["escape"], False),
    ]),
    "chinese": dict(language=0x0804, conversion=0x1, steps=[
        *[(f"type {c}", [c], c == "o") for c in "nihao"],
        ("left in the composition", ["left"], True),
        ("right in the composition", ["right"], False),
        ("1 takes the first candidate", ["1"], True),
        *[(f"type {c}", [c], False) for c in "nihao"],
        ("escape", ["escape"], True),
        ("escape again", ["escape"], False),
    ]),
}

user32 = ctypes.WinDLL("user32", use_last_error=True)
imm32 = ctypes.WinDLL("imm32", use_last_error=True)
user32.SendMessageTimeoutW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM,
                                       wintypes.UINT, wintypes.UINT, ctypes.POINTER(ctypes.c_size_t)]
user32.SendMessageTimeoutW.restype = ctypes.c_size_t
imm32.ImmGetDefaultIMEWnd.argtypes = [wintypes.HWND]
imm32.ImmGetDefaultIMEWnd.restype = wintypes.HWND
user32.LoadKeyboardLayoutW.argtypes = [wintypes.LPCWSTR, wintypes.UINT]
user32.LoadKeyboardLayoutW.restype = ctypes.c_void_p


class GUITHREADINFO(ctypes.Structure):
    _fields_ = [("cbSize", wintypes.DWORD), ("flags", wintypes.DWORD), ("hwndActive", wintypes.HWND),
                ("hwndFocus", wintypes.HWND), ("hwndCapture", wintypes.HWND), ("hwndMenuOwner", wintypes.HWND),
                ("hwndMoveSize", wintypes.HWND), ("hwndCaret", wintypes.HWND), ("rcCaret", wintypes.RECT)]


def thread_info(hwnd):
    """The GUI state of `hwnd`'s thread: its focus window and system caret
    (screen pixels), which IMM32 input methods place their windows by."""
    info = GUITHREADINFO(cbSize=ctypes.sizeof(GUITHREADINFO))
    thread = user32.GetWindowThreadProcessId(hwnd, None)
    if not user32.GetGUIThreadInfo(thread, ctypes.byref(info)):
        return None, None
    caret = None
    if info.hwndCaret:
        r = info.rcCaret
        top_left, bottom_right = wintypes.POINT(r.left, r.top), wintypes.POINT(r.right, r.bottom)
        user32.ClientToScreen(info.hwndCaret, ctypes.byref(top_left))
        user32.ClientToScreen(info.hwndCaret, ctypes.byref(bottom_right))
        caret = [top_left.x, top_left.y, bottom_right.x - top_left.x, bottom_right.y - top_left.y]
    return info.hwndFocus, caret


WM_IME_CONTROL = 0x0283
IMC_GETCONVERSIONMODE, IMC_SETCONVERSIONMODE, IMC_GETOPENSTATUS, IMC_SETOPENSTATUS = 1, 2, 5, 6


def ime_control(focus, command, value=0):
    """WM_IME_CONTROL to `focus`'s default IME window, as the language bar
    and IME switchers do from outside the app: None when it doesn't answer."""
    window = imm32.ImmGetDefaultIMEWnd(focus) if focus else None
    if not window:
        return None
    result = ctypes.c_size_t()
    if not user32.SendMessageTimeoutW(window, WM_IME_CONTROL, command, value, 0x2, 2000, ctypes.byref(result)):
        return None
    return result.value


def ime_state(focus):
    return dict(open=ime_control(focus, IMC_GETOPENSTATUS), conversion=ime_control(focus, IMC_GETCONVERSIONMODE))


class TextEditEvents:
    """UI Automation's TextEdit events (composition, its end, the conversion
    target), which the managed client predates: kept through the COM client
    on a thread of its own (MTA), each with the time it came."""

    KINDS = {1: "AutoCorrect", 2: "Composition", 3: "CompositionFinalized", 4: "AutoComplete"}

    def __init__(self, hwnd):
        self.hwnd = hwnd
        self.kept = []
        self.lock = threading.Lock()
        self.ready = threading.Event()
        self.stop = threading.Event()
        self.error = None
        self.asks = __import__("queue").Queue()
        threading.Thread(target=self.run, daemon=True).start()
        self.ready.wait(20)

    def keep(self, kind, sender, detail):
        try:
            source = f"{sender.CurrentLocalizedControlType}:{sender.CurrentName}"
        except Exception:
            source = "?"
        with self.lock:
            self.kept.append(dict(at=int(time.time() * 1000), type=kind, source=source, detail=detail, com=True))

    def run(self):
        try:
            # comtypes initializes COM as it is imported, in the importing
            # thread: this one, multithreaded, as event handlers want.
            sys.coinit_flags = 0
            import comtypes
            import comtypes.client
            comtypes.client.GetModule("UIAutomationCore.dll")
            from comtypes.gen import UIAutomationClient as U

            def strings(value):
                try:
                    if isinstance(value, (list, tuple)):
                        return list(value)
                    if hasattr(value, "unpack"):
                        return list(value.unpack())
                    return list(value[0].unpack())
                except Exception as error:
                    return [f"? {type(value).__name__}: {error}"]
            events = self

            class Handler(comtypes.COMObject):
                _com_interfaces_ = [U.IUIAutomationTextEditTextChangedEventHandler, U.IUIAutomationEventHandler]

                def HandleTextEditTextChangedEvent(self, sender, kind, texts):
                    events.keep("TextEdit." + TextEditEvents.KINDS.get(kind, str(kind)), sender, strings(texts))
                    return 0

                def HandleAutomationEvent(self, sender, event_id):
                    events.keep("TextEdit.ConversionTargetChanged" if event_id == 20033 else f"event {event_id}", sender, None)
                    return 0
            uia = comtypes.client.CreateObject(U.CUIAutomation8, interface=U.IUIAutomation3)
            root = uia.ElementFromHandle(self.hwnd)
            handler = Handler()
            for kind in self.KINDS:
                uia.AddTextEditTextChangedEventHandler(root, U.TreeScope_Subtree, kind, None, handler)
            uia.AddAutomationEventHandler(20033, root, U.TreeScope_Subtree, None, handler)
            self.uia, self.U = uia, U
            self.ready.set()
            while not self.stop.is_set():
                try:
                    ask, answer = self.asks.get(timeout=.2)
                except Exception:
                    continue
                try:
                    answer.put(ask())
                except Exception as error:
                    answer.put(f"error: {error!r}")
            uia.RemoveAllEventHandlers()
        except Exception as error:
            self.error = repr(error)
            self.ready.set()

    def ask(self, what, timeout=10):
        """Run `what` on the COM client's own thread and give its answer."""
        import queue
        if self.error or not self.ready.is_set():
            return None
        answer = queue.Queue()
        self.asks.put((what, answer))
        try:
            return answer.get(timeout=timeout)
        except queue.Empty:
            return "error: no answer"

    def selection_boxes(self):
        """The focused element's selections' boxes as its provider gives
        them (COM's raw doubles: the managed client turns some into Rect.Empty)."""
        def read():
            U = self.U
            focused = self.uia.GetFocusedElement()
            pattern = focused.GetCurrentPattern(10014)  # UIA_TextPatternId
            if not pattern:
                return None
            text = pattern.QueryInterface(U.IUIAutomationTextPattern)
            ranges = text.GetSelection()
            return [list(ranges.GetElement(i).GetBoundingRectangles() or ()) for i in range(ranges.Length)]
        return self.ask(read)

    def drain(self):
        with self.lock:
            kept, self.kept = self.kept, []
        return kept

    def close(self):
        self.stop.set()


def top_windows():
    """Every visible top-level window: {hwnd: (class, [left, top, width, height])}."""
    import windows_input as win
    found = {}
    name = ctypes.create_unicode_buffer(256)

    def each(hwnd, _):
        if win.user32.IsWindowVisible(hwnd):
            win.user32.GetClassNameW(hwnd, name, 256)
            r = wintypes.RECT()
            win.user32.GetWindowRect(hwnd, ctypes.byref(r))
            if r.right > r.left and r.bottom > r.top:
                found[int(hwnd)] = (name.value, [r.left, r.top, r.right - r.left, r.bottom - r.top])
        return True
    win.user32.EnumWindows(win.WNDENUMPROC(each), 0)
    return found


def candidate_windows(field_rect, before):
    """An input method's windows showing: classic candidate windows by
    class, any other visible top-level window not in `before`
    (`top_windows` as the input method opened), and Windows 11's host,
    which window enumeration doesn't list, by hit-testing below the field's
    first line. Each with its class and screen box."""
    import windows_input as win
    found = [dict(kind="classic" if cls in win.CANDIDATE_CLASSES else "new", cls=cls, rect=rect)
             for hwnd, (cls, rect) in top_windows().items()
             if cls in win.CANDIDATE_CLASSES or hwnd not in before]
    left, top, width, _ = field_rect
    points = [(left + dx, top + dy) for dy in range(24, 120, 12) for dx in range(8, min(width, 400), 40)]
    host = win.host_at(points)
    if host and host[0] == "host":
        r = wintypes.RECT()
        win.user32.GetWindowRect(host[1], ctypes.byref(r))
        found.append(dict(kind="host", cls="Windows.UI.Core.CoreWindow", rect=[r.left, r.top, r.right - r.left, r.bottom - r.top]))
    return found


def layout_for(language):
    """The user's keyboard layout (HKL) of `language`, loaded if need be."""
    import windows_input as win
    found = win.loaded_layout(language)
    if found is None:
        user32.LoadKeyboardLayoutW(f"{language:08X}", 0)
        found = win.loaded_layout(language)
    return found


def screenshot(rect, path):
    """The screen around a field's box: it, a margin and what shows below it
    (an input method's candidates). zgx's own window comes out black on the
    runner (its swap chain isn't in the screen's copy, nor in `PrintWindow`'s),
    so its shots show the candidates alone."""
    import windows_input as win
    left, top, width, _ = rect
    x, y = max(0, left - 24), max(0, top - 24)
    win.save_png(win.capture_rect(x, y, width + 260, 420), path)
    return dict(path=path.name, origin=[x, y])


def survey(args):
    import windows_input as win
    ime = IMES[args.ime]
    out = args.output
    out.mkdir(parents=True, exist_ok=True)
    if args.app.startswith("zgx"):
        command = [str(args.binary), "--smoke-test"]
    else:
        script = out / f"{args.app}.ps1"
        source = uia_survey.WIN32 if args.app == "win32" else uia_survey.WPF
        script.write_text(uia_survey.reference(source, uia_survey.TEXT_VIEW), encoding="utf-8-sig")
        command = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Sta", "-File", str(script)]
    env = dict(__import__("os").environ)
    env.pop("ZGX_TSF", None)
    if args.app == "zgx-imm32":
        env["ZGX_TSF"] = "0"
    log = (out / "application.log").open("w", encoding="utf-8")
    app = subprocess.Popen(command, stdout=log, stderr=subprocess.STDOUT, creationflags=NO_WINDOW, env=env)
    uia = uia_survey.Uia()
    edits = None
    layout = layout_for(ime["language"])
    result = dict(app=args.app, ime=args.ime, layout=hex(layout or 0), fields={})
    try:
        if layout is None:
            raise RuntimeError(f"no keyboard layout of language {ime['language']:#06x}: is the input method installed?")
        window = win.wait_window(app, 60)
        win.activate(window)
        hwnd = int(getattr(window, "value", window))
        result["dpi"] = win.dpi(hwnd)
        uia.ask(f"listen {hwnd}")
        edits = TextEditEvents(hwnd)
        result["text_edit_listener"] = edits.error or "listening"

        def find(name):
            return next((row for row in uia.ask(f"tree {hwnd}") if row["name"] == name), None)
        deadline = time.monotonic() + 30
        while not all(find(name) for name in FIELDS):
            if time.monotonic() > deadline:
                raise AssertionError("the survey's fields never showed")
            time.sleep(.5)
        time.sleep(1)

        def drain():
            got = uia.ask("drain") + (edits.drain() if edits else [])
            return sorted(got, key=lambda e: e.get("at", 0))

        def settle(quiet=.6, limit=4.):
            got, last, deadline = [], time.monotonic(), time.monotonic() + limit
            while time.monotonic() < deadline:
                more = drain()
                if more:
                    got += more
                    last = time.monotonic()
                elif time.monotonic() - last > quiet:
                    break
                time.sleep(.05)
            return got

        shots = 0
        # The windows showing before any input method's: what shows later is its.
        baseline = top_windows()

        def step(label, action, field_rect, shot=False):
            nonlocal shots
            drain()
            action()
            events = settle()
            state = uia.ask("state")
            focus, caret = thread_info(hwnd)
            entry = dict(step=label, events=events[:80], **state, system_caret=caret, ime=ime_state(focus),
                         com_boxes=edits.selection_boxes() if edits else None,
                         candidate_windows=candidate_windows(field_rect, baseline))
            if shot:
                shots += 1
                entry["screenshot"] = screenshot(field_rect, out / f"{shots:02d}-{label.replace(' ', '-')}.png")
            return entry

        for name in FIELDS:
            row = find(name)
            left, top, width, height = row["rect"]
            steps = []

            def click():
                win.activate(window)
                win.click(window, *win.to_client(window, left + width // 2, top + min(height // 2, 14)))
            steps.append(step("click", click, row["rect"]))
            # The caret inside the text: after "Hello " in the entry, after
            # "Second " on the text view's second line.
            place = ["ctrl+home"] + (["down", "home"] + ["right"] * 7 if name == "Survey text view" else ["right"] * 6)
            steps.append(step("place the caret", lambda: win.key(*place), row["rect"]))
            focus, _ = thread_info(hwnd)
            before = ime_state(focus)

            def switch():
                win.use_layout(hwnd, layout)
                time.sleep(.5)
                f, _ = thread_info(hwnd)
                ime_control(f, IMC_SETOPENSTATUS, 1)
                ime_control(f, IMC_SETCONVERSIONMODE, ime["conversion"])
                time.sleep(.3)
                opened["by"] = "WM_IME_CONTROL" if ime_control(f, IMC_GETOPENSTATUS) == 1 else None
                if not opened["by"] and args.ime == "japanese":
                    # The IME-on key (VK_IME_ON), which the Japanese IME takes.
                    win._send(win._vk(0x16), win._vk(0x16, up=True))
                    time.sleep(.3)
                    opened["by"] = "VK_IME_ON"
            opened = {}
            steps.append(step("switch to the input method and open it", switch, row["rect"], True))
            steps[-1]["ime_before"] = before
            steps[-1]["opened_by"] = opened.get("by")
            for label, keys, shot in ime["steps"]:
                steps.append(step(label, lambda keys=keys: win.key(*keys), row["rect"], shot))
            result["fields"][name] = dict(node=row, steps=steps)
            # Back to the window's own layout for the next field's keys.
            win.key("escape")
            time.sleep(.3)
        result["log"] = log.name
    except Exception as error:
        result["error"] = repr(error)
        raise
    finally:
        (out / "ime.json").write_text(json.dumps(result, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
        print("SURVEY written", out / "ime.json", flush=True)
        if edits:
            edits.close()
        uia.close()
        if app.poll() is None:
            app.kill()
        log.close()


def inserted(base, text):
    """What `text` holds that `base` doesn't, between their common start and end."""
    if base is None or text is None or not isinstance(text, str):
        return text
    start = 0
    while start < min(len(base), len(text)) and base[start] == text[start]:
        start += 1
    end = 0
    while end < min(len(base), len(text)) - start and base[-1 - end] == text[-1 - end]:
        end += 1
    return dict(at=start, removed=base[start:len(base) - end], text=text[start:len(text) - end])


def compare(surveys):
    """Side by side, step by step: what each app shows and tells."""
    apps = [s["app"] for s in surveys]
    print("apps:", ", ".join(f"{s['app']} ({s.get('error') or 'ok'}; COM TextEdit {s.get('text_edit_listener')})"
                             for s in surveys))
    for name in FIELDS:
        print(f"\n===== {name}")
        runs = [s["fields"].get(name, {}).get("steps", []) for s in surveys]
        bases = []
        for steps in runs:
            placed = next((s for s in steps if s["step"] == "place the caret"), {})
            bases.append(placed.get("text") if isinstance(placed.get("text"), str) else placed.get("value"))
        for index in range(max(map(len, runs))):
            label = next((steps[index]["step"] for steps in runs if index < len(steps)), "?")
            print(f"\n-- {label}")
            for app, steps, base in zip(apps, runs, bases):
                if index >= len(steps):
                    print(f"   {app}: (no step)")
                    continue
                s = steps[index]
                text = s.get("text") if isinstance(s.get("text"), str) else s.get("value")
                print(f"   {app}: shows {inserted(base, text)} sel {s.get('selections')} at {s.get('com_boxes')}"
                      f" caret {s.get('system_caret')} ime {s.get('ime')}" + (f" opened by {s['opened_by']}" if "opened_by" in s else ""))
                if s.get("candidate_windows"):
                    print(f"   {' ' * len(app)}  candidates {[(c['cls'], c['rect']) for c in s['candidate_windows']]}")
                told = [e["type"] + (f" {e['detail']}" if e.get("detail") not in (None, "") else "") + f" @{e['source']}"
                        for e in s.get("events", [])]
                if told:
                    print(f"   {' ' * len(app)}  told {told}")
                if s.get("screenshot"):
                    print(f"   {' ' * len(app)}  screenshot {s['screenshot']}")


def main():
    if "--compare" in sys.argv:
        paths = sys.argv[sys.argv.index("--compare") + 1:]
        surveys = [json.loads(pathlib.Path(p).read_text(encoding="utf-8")) for p in paths if pathlib.Path(p).is_file()]
        return compare(surveys)
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--app", choices=("zgx", "zgx-imm32", "win32", "wpf"), required=True)
    parser.add_argument("--binary", type=pathlib.Path)
    parser.add_argument("--ime", choices=tuple(IMES), required=True)
    parser.add_argument("--output", type=pathlib.Path, required=True)
    args = parser.parse_args()
    args.output = args.output.resolve()
    if args.app.startswith("zgx"):
        if not args.binary or not args.binary.is_file():
            parser.error("--app zgx needs --binary, the built atspi_text example")
        args.binary = args.binary.resolve()
    survey(args)


if __name__ == "__main__":
    sys.exit(main())
