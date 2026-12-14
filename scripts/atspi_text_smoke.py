#!/usr/bin/env python3
"""zgx's text fields and controls as Orca gets them, against what GTK gives
it: the `atspi_text` example over a private AT-SPI bus with Orca running (its
speech read from its debug log), driven by real keys (xdotool on Xvfb), and
each check reading AT-SPI's answers and events and what Orca said.

Checks (each says what GTK3 and GTK4 do, from `atspi_text_survey.py`):
  password  The password field is AT-SPI's password text. Typed into, it
            tells bullets (text-changed carries "•") and Orca speaks
            bullets, never the keys typed.
  text      Words, sentences and lines around an offset, by AT-SPI's older
            calls (GetTextAtOffset, GetTextBeforeOffset, GetTextAfterOffset)
            and by GetStringAtOffset's sentence, are what GTK3 answers for
            the same entry and text view, where zgx had none of the older
            calls and refused sentences.
  editable  The entry is AT-SPI's EditableText, as GTK's is, and inserts,
            deletes, copies, cuts, pastes and sets its text through it, the
            app's own text changing each time (before, no EditableText).
  activate  The entry's and the password field's one action is
            "activate", as a GtkEntry's is, and does what Return in it
            does (before, no action).
  drop-down The drop-down tells its choice (its `valuetext`, as GTK4's
            does), which Orca says on focus ("combo box, Apple", as for
            GTK3's), and opens by its one action, as GTK's press does
            (before, Orca said no choice and it had no action).
  combo     The editable combo box (a combobox's field, as the command
            palette's) is AT-SPI's combo box with Text and EditableText, as
            GTK's combo box entry's text is: its typed text read and edited
            through them (before, it had neither: its text unread).
  attributes The entry's text tells its font, size (in points), weight and
            colour as default attributes and as its run's, as GTK's does,
            and Orca's read-formatting (Orca+F) says them (before, both
            were empty and Orca said none).
  rich      Rich text's spans each tell their look as attribute runs, as
            GTK's label with Pango markup and a browser's paragraph do: the
            bold span weight 700 over its four characters, the struck one
            strikethrough (before, the text had no attributes at all).
  heading   The heading tells its level (`level` 1), as a browser's does,
            which Orca says as "heading level 1" (before, no level), and
            has its text as Text, as a browser's (before, none).
  states    Controls' states and relations as GTK's: the slider, progress
            bar and stepper horizontal; the stepper a field (Text and
            EditableText) moving by its step (1); a radio button a member
            of its group; the window active, not focusable or focused; and
            a focus moving says the old node lost it before the new one
            gained it (before, each of these differed).
  orca-keys The window says it is active (window:activate), and Orca's
            commands stay Orca's: keypad Enter ("where am I") in the text
            view is spoken and types nothing, as in GTK, where before it
            typed a newline (libatspi grabs Orca's keys on the focused X
            window only once told of a window:activate).
"""
import argparse
import json
import os
import pathlib
import re
import select
import subprocess
import sys
import time
from platform_smoke import private_runtime, stop, wait_for_wm

CHECKS = ("password", "text", "editable", "activate", "drop-down", "combo", "attributes", "rich", "heading", "controls", "states", "list",
          "orca-keys")


class Session:
    """A private X display and AT-SPI bus, Orca on it, and the app."""

    def __init__(self, args):
        import gi
        gi.require_version("Atspi", "2.0")
        from gi.repository import Atspi, Gio, GLib
        self.Atspi, self.GLib = Atspi, GLib
        self.out = args.output
        self.owned = []
        self.events = []
        env = os.environ
        with (self.out / "xvfb.log").open("w") as log:
            xvfb = subprocess.Popen(["Xvfb", "-r", "-noreset", "-displayfd", "1", "-screen", "0", "1280x960x24", "-ac"],
                                    stdout=subprocess.PIPE, stderr=log, text=True)
        self.owned.append(xvfb)
        if not select.select([xvfb.stdout], [], [], 30)[0]:
            raise RuntimeError("Xvfb never started")
        runtime = args.runtime
        env.update(DISPLAY=":" + xvfb.stdout.readline().strip(), XDG_RUNTIME_DIR=runtime, WINIT_X11_SCALE_FACTOR="1",
                   XDG_CONFIG_HOME=runtime + "/config", XDG_CACHE_HOME=runtime + "/cache", XDG_DATA_HOME=runtime + "/data",
                   GSETTINGS_BACKEND="memory", LANG="C.UTF-8")
        for name in ("WAYLAND_DISPLAY", "AT_SPI_BUS_ADDRESS", "NO_AT_BRIDGE", "GTK_A11Y", "ZGX_IME"):
            env.pop(name, None)
        with (self.out / "openbox.log").open("w") as log:
            self.owned.append(subprocess.Popen(["openbox"], stdout=log, stderr=log))
        wait_for_wm(env)
        with (self.out / "a11y-bus.log").open("w") as log:
            self.owned.append(subprocess.Popen(["/usr/libexec/at-spi-bus-launcher", "--launch-immediately", "--a11y=1", "--screen-reader=1"],
                                               stdout=log, stderr=log, start_new_session=True))
        session = Gio.bus_get_sync(Gio.BusType.SESSION, None)

        def call(interface, method, parameters):
            return session.call_sync("org.a11y.Bus", "/org/a11y/bus", interface, method, parameters, None,
                                     Gio.DBusCallFlags.NO_AUTO_START, 2000, None)
        deadline = time.monotonic() + 10
        while True:
            try:
                for name in ("IsEnabled", "ScreenReaderEnabled"):
                    call("org.freedesktop.DBus.Properties", "Set", GLib.Variant("(ssv)", ("org.a11y.Status", name, GLib.Variant("b", True))))
                address = call("org.a11y.Bus", "GetAddress", None).unpack()[0]
                break
            except GLib.Error:
                if time.monotonic() > deadline:
                    raise
                time.sleep(.05)
        # What the session bus starts (a portal asked for settings) stays off
        # the accessibility bus, as in web_view_smoke.start_orca: one that
        # never answered held Orca for its 15 s reply timeout.
        subprocess.run(["gdbus", "call", "--session", "--dest", "org.freedesktop.DBus", "--object-path", "/org/freedesktop/DBus",
                        "--method", "org.freedesktop.DBus.UpdateActivationEnvironment", "{'NO_AT_BRIDGE': '1', 'GTK_A11Y': 'none'}"],
                       check=True, capture_output=True)
        env["AT_SPI_BUS_ADDRESS"] = address
        self.debug = self.out / "orca-debug.log"
        with (self.out / "orca.log").open("w") as log:
            orca = subprocess.Popen([sys.executable, str(pathlib.Path(__file__).with_name("orca_line_buffered.py")), "--replace",
                                     "--debug-file=" + str(self.debug)], stdout=log, stderr=log)
        self.owned.append(orca)
        deadline = time.monotonic() + 30
        while "Screen reader on." not in self.spoken():
            if time.monotonic() > deadline or orca.poll() is not None:
                raise RuntimeError("Orca never started; see orca.log")
            time.sleep(.2)
        Atspi.init()
        self.context = GLib.MainContext.default()
        self.listener = Atspi.EventListener.new(self.record)
        for kind in ("object:state-changed", "object:text-changed", "object:text-caret-moved", "object:text-selection-changed",
                     "object:selection-changed", "window:activate", "window:deactivate"):
            assert self.listener.register(kind), kind
        self.app_log = self.out / "application.log"
        with self.app_log.open("w") as log:
            self.app = subprocess.Popen([str(args.binary), "--smoke-test"], stdout=log, stderr=log)
        self.owned.append(self.app)
        self.wait_for(lambda: self.find("Survey password"), "the app's fields on the AT-SPI desktop", 40)
        title = "zgx text survey"
        deadline = time.monotonic() + 60
        while f"Active window is [frame: '{title}'" not in self.debug.read_text(errors="replace"):
            if time.monotonic() > deadline:
                raise AssertionError("Orca never made the app's window its active one; see orca-debug.log")
            time.sleep(.2)

    def close(self):
        for process in reversed(self.owned):
            stop(process)

    def spoken(self):
        text = self.debug.read_text(errors="replace") if self.debug.exists() else ""
        return [m.group(1) for m in re.finditer(r"SPEECH OUTPUT: '([^']*)'", text)]

    def record(self, event, *_):
        data = event.any_data if isinstance(getattr(event, "any_data", None), str) else None
        try:
            source = f"{event.source.get_role_name()}:{event.source.get_name()}"
        except Exception:
            source = "?"
        self.events.append(dict(type=event.type, source=source, detail1=event.detail1, detail2=event.detail2, data=data))

    def pump(self):
        while self.context.pending():
            self.context.iteration(False)

    def wait_for(self, function, what, timeout=10):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            self.pump()
            try:
                value = function()
                if value:
                    return value
            except self.GLib.Error:
                pass
            time.sleep(.05)
        raise AssertionError("timed out: " + what)

    def nodes(self):
        result = []

        def visit(node, depth):
            if node is None or depth > 40:
                return
            node.clear_cache()
            result.append(node)
            for index in range(node.get_child_count()):
                visit(node.get_child_at_index(index), depth + 1)
        desktop = self.Atspi.get_desktop(0)
        for index in range(desktop.get_child_count()):
            child = desktop.get_child_at_index(index)
            if child is not None and child.get_process_id() == self.app.pid:
                visit(child, 0)
        return result

    def find(self, name):
        return next((node for node in self.nodes() if node.get_name() == name), None)

    def settle(self, quiet=.6, limit=5.):
        """Until no event arrives and Orca says nothing for `quiet` s."""
        deadline = time.monotonic() + limit
        seen, last = (len(self.events), len(self.spoken())), time.monotonic()
        while time.monotonic() < deadline:
            self.pump()
            now = (len(self.events), len(self.spoken()))
            if now != seen:
                seen, last = now, time.monotonic()
            elif time.monotonic() - last > quiet:
                return
            time.sleep(.05)

    def step(self, action):
        """Run `action`; what it made happen: the events and Orca's speech."""
        mark, said = len(self.events), len(self.spoken())
        action()
        self.settle()
        return self.events[mark:], self.spoken()[said:]

    def click(self, node):
        box = self.Atspi.Component.get_extents(node, self.Atspi.CoordType.SCREEN)
        x, y = box.x + min(box.width // 2, 40), box.y + min(box.height // 2, 14)
        return self.step(lambda: subprocess.run(["xdotool", "mousemove", str(x), str(y), "click", "1"], check=True))

    def keys(self, *keys):
        return self.step(lambda: subprocess.run(["xdotool", "key", "--delay", "80", *keys], check=True))

    def type(self, text):
        return self.step(lambda: subprocess.run(["xdotool", "type", "--delay", "120", text], check=True))

    def field_log(self):
        lines = [line for line in self.app_log.read_text(errors="replace").splitlines() if line.startswith("FIELD ")]
        return lines[-1] if lines else ""


def check_password(s, report):
    """GTK3 and GTK4: role password text; typing "!" Orca says "●" (the
    character inserted), never "!"."""
    field = s.find("Survey password")
    s.click(field)
    s.wait_for(lambda: field.get_state_set().contains(s.Atspi.StateType.FOCUSED), "the password field focused")
    s.keys("End")
    events, speech = s.type("ab!")
    s.wait_for(lambda: 'password="secretab!"' in s.field_log(), "the typing reaching the field")
    s.keys("BackSpace", "BackSpace", "BackSpace")
    role = field.get_role_name()
    inserted = [e["data"] for e in events if e["type"].startswith("object:text-changed:insert") and e["source"].endswith(":Survey password")]
    leaked = [said for said in speech if said.strip() in ("a", "b", "!", "exclamation", "exclaim")]
    report.update(password_role=role, password_inserted=inserted, password_speech=speech)
    failures = []
    if role != "password text":
        failures.append(f"the password field is {role!r} to AT-SPI, not 'password text'")
    if not inserted or any(set(text) != {"\u2022"} for text in inserted):
        failures.append(f"the password field told AT-SPI {inserted!r}, not bullets")
    if leaked:
        failures.append(f"Orca said what was typed into the password field: {speech!r}")
    elif not any("\u2022" in said or "bullet" in said for said in speech):
        failures.append(f"Orca said no bullet for the typed keys: {speech!r}")
    assert not failures, "; ".join(failures)


# GTK3's answers (atspi_text_survey.py): field, call, boundary, offset, answer.
GTK_TEXT = (
    ("Survey entry", "at", "WORD_START", 13, ("Second ", 13, 20)),
    ("Survey entry", "at", "SENTENCE_START", 13, ("Second sentence here.", 13, 34)),
    ("Survey entry", "at", "SENTENCE_END", 13, (" Second sentence here.", 12, 34)),
    ("Survey entry", "at", "LINE_START", 13, ("Hello world. Second sentence here.", 0, 34)),
    ("Survey entry", "before", "WORD_START", 13, ("world. ", 6, 13)),
    ("Survey entry", "before", "SENTENCE_START", 13, ("Hello world. ", 0, 13)),
    ("Survey entry", "before", "SENTENCE_END", 13, ("Hello world.", 0, 12)),
    ("Survey entry", "before", "LINE_START", 13, ("", 0, 0)),
    ("Survey entry", "after", "WORD_START", 13, ("sentence ", 20, 29)),
    ("Survey entry", "after", "SENTENCE_START", 13, ("", 34, 34)),
    ("Survey entry", "after", "SENTENCE_END", 13, ("", 34, 34)),
    ("Survey entry", "after", "LINE_START", 13, ("", 34, 34)),
    ("Survey entry", "string", "SENTENCE", 13, ("Second sentence here.", 13, 34)),
    ("Survey text view", "at", "WORD_START", 0, ("First ", 0, 6)),
    ("Survey text view", "at", "WORD_START", 25, ("Second ", 20, 27)),
    ("Survey text view", "at", "SENTENCE_START", 0, ("First line of text.\n", 0, 20)),
    ("Survey text view", "at", "SENTENCE_START", 25, ("Second line, which is a little longer than the first.\n", 20, 74)),
    ("Survey text view", "at", "SENTENCE_END", 0, ("First line of text.", 0, 19)),
    ("Survey text view", "at", "SENTENCE_END", 25, ("\nSecond line, which is a little longer than the first.", 19, 73)),
    ("Survey text view", "at", "LINE_START", 0, ("First line of text.\n", 0, 20)),
    ("Survey text view", "at", "LINE_START", 25, ("Second line, which is a little longer than the first.\n", 20, 74)),
    ("Survey text view", "before", "WORD_START", 0, ("", 0, 0)),
    ("Survey text view", "before", "WORD_START", 25, ("text.\n", 14, 20)),
    ("Survey text view", "before", "SENTENCE_START", 0, ("", 0, 0)),
    ("Survey text view", "before", "SENTENCE_START", 25, ("First line of text.\n", 0, 20)),
    ("Survey text view", "before", "SENTENCE_END", 0, ("", 0, 0)),
    ("Survey text view", "before", "SENTENCE_END", 25, ("First line of text.", 0, 19)),
    ("Survey text view", "before", "LINE_START", 0, ("", 0, 0)),
    ("Survey text view", "before", "LINE_START", 25, ("First line of text.\n", 0, 20)),
    ("Survey text view", "after", "WORD_START", 0, ("line ", 6, 11)),
    ("Survey text view", "after", "WORD_START", 25, ("line, ", 27, 33)),
    ("Survey text view", "after", "SENTENCE_START", 0, ("Second line, which is a little longer than the first.\n", 20, 74)),
    ("Survey text view", "after", "SENTENCE_START", 25, ("Third.", 74, 80)),
    ("Survey text view", "after", "SENTENCE_END", 0, ("\nSecond line, which is a little longer than the first.", 19, 73)),
    ("Survey text view", "after", "SENTENCE_END", 25, ("\nThird.", 73, 80)),
    ("Survey text view", "after", "LINE_START", 0, ("Second line, which is a little longer than the first.\n", 20, 74)),
    ("Survey text view", "after", "LINE_START", 25, ("Third.", 74, 80)),
    ("Survey text view", "string", "SENTENCE", 0, ("First line of text.\n", 0, 20)),
    ("Survey text view", "string", "SENTENCE", 25, ("Second line, which is a little longer than the first.\n", 20, 74)),
)


def check_text(s, report):
    """GTK3 and GTK4 answer every one of these calls; GTK3's answers."""
    Text, wrong = s.Atspi.Text, []
    for name, call, boundary, offset, want in GTK_TEXT:
        node = s.find(name)
        try:
            if call == "string":
                got = Text.get_string_at_offset(node, offset, s.Atspi.TextGranularity.SENTENCE)
            else:
                got = getattr(Text, f"get_text_{call}_offset")(node, offset, getattr(s.Atspi.TextBoundaryType, boundary))
            got = (got.content, got.start_offset, got.end_offset)
        except s.GLib.Error as error:
            got = error.message
        if got != want:
            wrong.append(f"{name} {call} {boundary} {offset}: {got!r}, GTK {want!r}")
    report.update(text_wrong=wrong)
    assert not wrong, f"{len(wrong)} of {len(GTK_TEXT)} answers differ from GTK's:\n" + "\n".join(wrong)


def check_editable(s, report):
    """GTK3 and GTK4: an entry's EditableText takes every call."""
    E, entry = s.Atspi.EditableText, s.find("Survey entry")
    start = "Hello world. Second sentence here."
    steps = (
        ("insert", lambda: E.insert_text(entry, 5, ",", 1), "Hello, world. Second sentence here."),
        ("delete", lambda: E.delete_text(entry, 5, 6), start),
        ("copy, paste", lambda: (E.copy_text(entry, 0, 6), E.paste_text(entry, 13)), "Hello world. Hello Second sentence here."),
        ("cut", lambda: E.cut_text(entry, 13, 19), start),
        ("paste the cut", lambda: E.paste_text(entry, 0), "Hello Hello world. Second sentence here."),
        ("set", lambda: E.set_text_contents(entry, start), start),
    )
    failures = []
    if "EditableText" not in entry.get_interfaces():
        failures.append(f"the entry has no EditableText: {entry.get_interfaces()}")
    for name, call, want in steps if not failures else ():
        try:
            call()
        except s.GLib.Error as error:
            failures.append(f"{name}: {error.message}")
            break
        try:
            s.wait_for(lambda: f"entry={json.dumps(want)}" in s.field_log(), f"the entry to read {want!r}", 5)
        except AssertionError:
            failures.append(f"{name}: the entry reads {s.field_log()!r}, not {want!r}")
            break
    report.update(editable_failures=failures)
    assert not failures, "; ".join(failures)


def check_activate(s, report):
    """GTK4 and GTK3: an entry's and a password entry's one action is
    "activate", which does what Return in it does."""
    Atspi, failures, names = s.Atspi, [], {}
    for name, which in (("Survey entry", "entry"), ("Survey password", "password")):
        node = s.find(name)
        actions = ([Atspi.Action.get_action_name(node, i) for i in range(Atspi.Action.get_n_actions(node))]
                   if "Action" in node.get_interfaces() else [])
        names[which] = actions
        if actions != ["activate"]:
            failures.append(f"the {which}'s actions are {actions}, not ['activate']")
            continue
        s.step(lambda node=node: Atspi.Action.do_action(node, 0))
        try:
            s.wait_for(lambda: f"FIELD activated {which}" in s.app_log.read_text(errors="replace"),
                       f"the {which} activated", 5)
        except AssertionError as error:
            failures.append(str(error))
    report.update(field_actions=names)
    assert not failures, "; ".join(failures)


def check_drop_down(s, report):
    """GTK3: Orca says "Survey drop down, combo box, Apple." and its press
    action opens it; GTK4: its valuetext is "Apple"."""
    Atspi, drop = s.Atspi, s.find("Survey drop down")
    expanded = lambda: drop.get_state_set().contains(Atspi.StateType.EXPANDED)
    attributes = Atspi.Accessible.get_attributes(drop) or {}
    _, speech = s.step(lambda: Atspi.Component.grab_focus(drop))
    s.wait_for(lambda: drop.get_state_set().contains(Atspi.StateType.FOCUSED), "the drop-down focused")
    actions = Atspi.Action.get_n_actions(drop) if "Action" in drop.get_interfaces() else 0
    report.update(drop_down_valuetext=attributes.get("valuetext"), drop_down_speech=speech, drop_down_actions=actions)
    failures = []
    if attributes.get("valuetext") != "Apple":
        failures.append(f"the drop-down's valuetext is {attributes.get('valuetext')!r}, not 'Apple'")
    if not any("Apple" in said for said in speech):
        failures.append(f"Orca said no choice for the drop-down: {speech!r}")
    if actions < 1:
        failures.append("the drop-down has no action to open it")
    else:
        s.step(lambda: Atspi.Action.do_action(drop, 0))
        try:
            s.wait_for(expanded, "the drop-down open", 5)
            s.keys("Escape")
            s.wait_for(lambda: not expanded(), "the drop-down closed again", 5)
        except AssertionError as error:
            failures.append(str(error))
    assert not failures, "; ".join(failures)


def check_combo(s, report):
    """GTK3: a combo box with an entry is a combo box whose text is the
    entry's, read and edited; Chrome: an editable combobox is a combo box
    with Text and EditableText."""
    combo, failures = s.find("Survey combo"), []
    interfaces = set(combo.get_interfaces())
    report.update(combo_role=combo.get_role_name(), combo_interfaces=sorted(interfaces))
    if combo.get_role_name() != "combo box":
        failures.append(f"the editable combo box is {combo.get_role_name()!r}, not a combo box")
    missing = {"Text", "EditableText"} - interfaces
    if missing:
        failures.append(f"the editable combo box lacks {sorted(missing)}: {sorted(interfaces)}")
    else:
        got = s.Atspi.Text.get_text(combo, 0, -1)
        if got != "Os":
            failures.append(f"the editable combo box's text is {got!r}, not 'Os'")
        s.Atspi.EditableText.insert_text(combo, 2, "lo", 2)
        try:
            s.wait_for(lambda: 'combo="Oslo"' in s.field_log(), "the combo box to read 'Oslo'", 5)
        except AssertionError:
            failures.append(f"inserting 'lo' left the combo box reading {s.field_log()!r}")
    assert not failures, "; ".join(failures)


def check_attributes(s, report):
    """GTK3: family-name Sans, size 10, weight 400, fg-color 0,0,0 (and more)
    by default and on the run at 0; Orca+F says them."""
    Text, entry = s.Atspi.Text, s.find("Survey entry")
    defaults = dict(Text.get_default_attributes(entry) or {})
    run, start, end = Text.get_attribute_run(entry, 0, True)
    run = dict(run or {})
    s.click(entry)
    s.wait_for(lambda: entry.get_state_set().contains(s.Atspi.StateType.FOCUSED), "the entry focused")
    s.keys("Home")
    _, speech = s.keys("Insert+f")
    report.update(attribute_defaults=defaults, attribute_run=[run, start, end], attribute_speech=speech)
    failures = []
    for name, attributes in (("default attributes", defaults), ("run at 0", run)):
        missing = [key for key in ("family-name", "size", "weight", "fg-color") if not attributes.get(key)]
        if missing:
            failures.append(f"the entry's {name} lack {missing}: {attributes}")
        elif not re.fullmatch(r"\d+(\.\d+)?", attributes["size"]) or float(attributes["size"]) > 20:
            failures.append(f"the entry's {name} size {attributes['size']!r} is not in points")
    if (start, end) != (0, 34):
        failures.append(f"the entry's run at 0 is {start}..{end}, not its whole text, 0..34")
    if not any("Sans" in said or "size" in said.lower() for said in speech):
        failures.append(f"Orca's read-formatting said none of the entry's attributes: {speech!r}")
    assert not failures, "; ".join(failures)


def check_rich(s, report):
    """GTK3: a label with markup "Plain <b>bold</b> and <s>struck</s> end"
    has runs 0..6 (none beyond the defaults), 6..10 weight 700, 15..21
    strikethrough true."""
    Text, label = s.Atspi.Text, s.find("Plain bold and struck end")
    assert label is not None, "no rich text label on the AT-SPI desktop"
    runs = {}
    for offset in (0, 6, 15):
        attributes, start, end = Text.get_attribute_run(label, offset, False)
        runs[offset] = (dict(attributes or {}), start, end)
    report.update(rich_runs={str(k): list(v) for k, v in runs.items()})
    failures = []
    if runs[6][1:] != (6, 10) or runs[6][0].get("weight") != "700":
        failures.append(f"the bold span's run is {runs[6]}, not weight 700 over 6..10")
    if runs[15][1:] != (15, 21) or runs[15][0].get("strikethrough") != "true":
        failures.append(f"the struck span's run is {runs[15]}, not strikethrough over 15..21")
    if runs[0][1:] != (0, 6) or "weight" in runs[0][0]:
        failures.append(f"the plain span's run is {runs[0]}, not 0..6 at the defaults")
    assert not failures, "; ".join(failures)


def check_heading(s, report):
    """Chrome and WebKit: a heading's `level` object attribute, and its
    text as Text, which Orca reads a character or word at a time."""
    heading = next((node for node in s.nodes() if node.get_role_name() == "heading"), None)
    assert heading is not None, "no heading on the AT-SPI desktop"
    attributes = s.Atspi.Accessible.get_attributes(heading) or {}
    text = (s.Atspi.Text.get_text(heading, 0, -1)
            if "Text" in heading.get_interfaces() else None)
    report.update(heading_attributes=dict(attributes), heading_text=text)
    failures = []
    if attributes.get("level") != "1":
        failures.append(f"the heading's level is {attributes.get('level')!r}, not '1': {dict(attributes)}")
    if not text or text != heading.get_name():
        failures.append(f"the heading's Text is {text!r}, not its name {heading.get_name()!r}")
    assert not failures, "; ".join(failures)


def check_controls(s, report):
    """GTK4: a notebook's tab is controller-for its page, and the page
    controlled-by the tab, which Orca follows (GTK3 and Chrome's
    `aria-controls` alike). zgx points at the page that shows, as Chrome
    does: GTK4 at the hidden one too."""
    Atspi, failures, seen = s.Atspi, [], {}

    def related(name, kind):
        node = s.find(name)
        if node is None:
            return None
        return sorted(f"{target.get_role_name()}:{target.get_name()}"
                      for relation in node.get_relation_set()
                      if relation.get_relation_type() == getattr(Atspi.RelationType, kind)
                      for target in (relation.get_target(i) for i in range(relation.get_n_targets())))

    def expect(name, kind, targets):
        got = related(name, kind)
        seen[f"{name} {kind.lower()}"] = got
        if got != targets:
            failures.append(f"{name} is {kind.lower()} {got}, not {targets}")

    expect("Tab one", "CONTROLLER_FOR", ["scroll pane:Page 1"])
    expect("Tab two", "CONTROLLER_FOR", [])
    expect("Page 1", "CONTROLLED_BY", ["page tab:Tab one"])
    two = s.find("Tab two")
    s.step(lambda: Atspi.Action.do_action(two, 0))
    try:
        s.wait_for(lambda: s.find("Page 2"), "page 2 shown", 5)
    except AssertionError as error:
        failures.append(str(error))
    expect("Tab two", "CONTROLLER_FOR", ["scroll pane:Page 2"])
    expect("Tab one", "CONTROLLER_FOR", [])
    expect("Page 2", "CONTROLLED_BY", ["page tab:Tab two"])
    s.step(lambda: Atspi.Action.do_action(s.find("Tab one"), 0))
    report.update(controls=seen)
    assert not failures, "; ".join(failures)


def check_states(s, report):
    """GTK3: slider, progress bar and spin button horizontal; the spin
    button Text and EditableText, minimum increment 1; radio buttons
    member-of their group; the frame active only; focus lost, then gained."""
    Atspi, failures = s.Atspi, []
    state = lambda node, name: node.get_state_set().contains(getattr(Atspi.StateType, name))
    for name in ("Survey scale", "Survey progress", "Survey spin"):
        if not state(s.find(name), "HORIZONTAL"):
            failures.append(f"{name} is not horizontal")
    spin = s.find("Survey spin")
    missing = {"Text", "EditableText"} - set(spin.get_interfaces())
    if missing:
        failures.append(f"the stepper lacks {sorted(missing)}: {spin.get_interfaces()}")
    if Atspi.Value.get_minimum_increment(spin) != 1:
        failures.append(f"the stepper's minimum increment is {Atspi.Value.get_minimum_increment(spin)}, not 1")
    one = s.find("One")
    members = [target.get_name() for relation in one.get_relation_set()
               if relation.get_relation_type() == Atspi.RelationType.MEMBER_OF
               for target in (relation.get_target(i) for i in range(relation.get_n_targets()))]
    if sorted(members) != ["One", "Two"]:
        failures.append(f"radio button One is a member of {members}, not One and Two")
    frame = next(node for node in s.nodes() if node.get_role_name() == "frame")
    if state(frame, "FOCUSABLE") or state(frame, "FOCUSED") or not state(frame, "ACTIVE"):
        failures.append(f"the frame's states are {[str(st) for st in frame.get_state_set().get_states()]}")
    s.click(s.find("Survey entry"))
    s.wait_for(lambda: state(s.find("Survey entry"), "FOCUSED"), "the entry focused")
    events, _ = s.keys("Tab")
    focus = [(e["detail1"], e["source"]) for e in events if e["type"] == "object:state-changed:focused"]
    if [gained for gained, _ in focus[:2]] != [0, 1]:
        failures.append(f"Tab said focus moved as {focus}, not the old node's loss before the new one's gain")
    report.update(states_focus_events=focus)
    assert not failures, "; ".join(failures)


def check_list(s, report):
    """GTK4: a list view's rows are a list's, which has the Selection
    interface, says which row is chosen, and tells `selection-changed` as
    the arrows choose another; a scrolled window is a scroll pane."""
    Atspi, failures = s.Atspi, []
    lst, scrolled = s.find("Survey list"), s.find("Survey scrolled")
    if lst.get_role_name() != "list":
        failures.append(f"the list is {lst.get_role_name()!r} to AT-SPI, not 'list'")
    if scrolled.get_role_name() != "scroll pane":
        failures.append(f"the scrolled area is {scrolled.get_role_name()!r} to AT-SPI, not 'scroll pane'")

    def chosen():
        if "Selection" not in lst.get_interfaces():
            return None
        lst.clear_cache()
        return [Atspi.Selection.get_selected_child(lst, i).get_name() for i in range(Atspi.Selection.get_n_selected_children(lst))]
    first = next((lst.get_child_at_index(i) for i in range(lst.get_child_count())
                  if lst.get_child_at_index(i).get_name() == "Row 1"), None)
    seen = {}
    if first is None:
        failures.append("the list has no Row 1")
    else:
        s.click(first)
        seen["click"] = chosen()
        events, _ = s.keys("Down")
        seen["Down"] = chosen()
        told = [e for e in events if e["type"] == "object:selection-changed" and e["source"] == "list:Survey list"]
        if seen["click"] != ["Row 1"] or seen["Down"] != ["Row 2"]:
            failures.append(f"the list's chosen rows are {seen}, not Row 1 on the click and Row 2 after Down")
        if not told:
            failures.append(f"Down told no selection-changed from the list: {[e['type'] for e in events]}")
    report.update(list=seen)
    assert not failures, "; ".join(failures)


def check_orca_keys(s, report):
    """GTK3 and GTK4: KP_Enter in a text view is Orca's where-am-I, spoken,
    and the view's text unchanged."""
    activated = [e for e in s.events if e["type"] == "window:activate" and e["source"] == "frame:zgx text survey"]
    report["window_activate"] = len(activated)
    view = s.find("Survey text view")
    s.click(view)
    s.wait_for(lambda: view.get_state_set().contains(s.Atspi.StateType.FOCUSED), "the text view focused")
    s.keys("ctrl+End")
    before = s.Atspi.Text.get_text(view, 0, -1)
    events, speech = s.keys("KP_Enter")
    after = s.Atspi.Text.get_text(view, 0, -1)
    report.update(kp_enter_speech=speech, kp_enter_typed=after != before)
    failures = []
    if not activated:
        failures.append("the app's window never said it was active (no window:activate)")
    if after != before:
        failures.append(f"Orca's keypad Enter reached the text view as typing: {after[len(before) - 6:]!r}")
    if not any("Survey text view" in said for said in speech):
        failures.append(f"Orca's where-am-I said nothing of the text view: {speech!r}")
    assert not failures, "; ".join(failures)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("binary", type=pathlib.Path)
    parser.add_argument("--output", type=pathlib.Path, required=True)
    parser.add_argument("--only", action="append", choices=CHECKS)
    parser.add_argument("--session", action="store_true", help=argparse.SUPPRESS)
    args = parser.parse_args()
    args.binary, args.output = args.binary.resolve(), args.output.resolve()
    if not args.binary.is_file():
        parser.error("build the atspi_text example first")
    args.output.mkdir(parents=True, exist_ok=True)
    if not args.session:
        env = dict(os.environ)
        for name in ("AT_SPI_BUS_ADDRESS", "DBUS_SESSION_BUS_ADDRESS", "DISPLAY", "WAYLAND_DISPLAY"):
            env.pop(name, None)
        command = ["dbus-run-session", "--", "/usr/bin/python3", str(pathlib.Path(__file__).resolve()), *sys.argv[1:], "--session"]
        raise SystemExit(subprocess.run(command, env=env).returncode)
    report = {}
    with private_runtime("zgx-atspi-text-") as runtime:
        args.runtime = runtime
        session = Session(args)
        try:
            for name in args.only or CHECKS:
                globals()["check_" + name.replace("-", "_")](session, report)
                report.setdefault("passed", []).append(name)
                print("ok", name, flush=True)
        finally:
            session.close()
            (args.output / "result.json").write_text(json.dumps(report, indent=1, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
