#!/usr/bin/env python3
"""What VoiceOver gets of zgx's text fields and controls, beside AppKit's.

    cargo build -p zgx-desktop --example atspi_text
    python3 scripts/macos_ax_survey.py target/debug/examples/atspi_text --output DIR
    python3 scripts/macos_ax_survey.py target/debug/examples/atspi_text --output DIR --check stepper

Opens AppKit's own controls (scripts/macos_ax_survey/appkit_reference.swift:
NSTextField, NSTextView, NSSecureTextField, NSComboBox, NSPopUpButton,
NSSlider, NSStepper, check box, radio buttons, NSProgressIndicator, a
styled label), then zgx's `atspi_text` example with the same names, and
reads each window through the AX API (scripts/macos_ax_survey/ax_survey.swift):
every element's attributes, parameterized attributes and actions, each
text's lines, selection, style runs and bounds, and the notifications a
few steps raise, done through accessibility as VoiceOver does them (focus,
a selection, an edit, a press, an increment). Then, each app launched again,
real keys in the entry, text view and password field (arrows, Option by
word, Command to a line's or the text's ends, Shift selecting, a character
typed and deleted, Command+A), with the focus, selection and notifications
after each, and the focus after each Tab from the password field. Writes
appkit.json and zgx.json, and prints, control by control and key by key,
where they differ.

With `--on-ci` (only where CI=true: CI's macOS runner, no one at it), no
idle check, and the Tab walk runs twice, with macOS's keyboard navigation
off (AppleKeyboardUIMode 0, the default: Tab goes between text fields and
lists) and on (2), the setting written before each app is launched.

With `--check`, zgx's window alone, each check asserting what AppKit's
control gives (exit 1 on a failure):
  values    Values are AppKit's types: a check box's and radio button's
            state an integer (0, 1), a stepper's its number (before,
            booleans and the stepper's text "3").
  attributes  No element tells what AppKit's controls leave out: an unknown
            subrole or orientation, empty bounds, requirement, selected
            children or linked elements, a placeholder off a text field, a
            value it hasn't, text attributes off text, a settable value or
            selection on a button, check box or radio button (before, every
            element had all of them).
  stepper   The stepper steps as an NSStepper does: AXIncrement and
            AXDecrement, the increment moving it from 3 to 4 with an
            AXValueChanged (before, no actions: VoiceOver's VO-Up did nothing).
  menu      The drop-down opens as a menu and closes as one, as an
            NSPopUpButton's does: pressed, AXMenuOpened; its menu's AXCancel
            closes it with AXMenuClosed. The combo box's AXExpanded is set
            open and closed, as an NSComboBox's is, and reads back so
            (before, no AXMenuOpened, no AXCancel and no AXExpanded).
  rows      A tree's row is disclosed and hidden by its AXDisclosing, as an
            NSOutlineView's row is, and says AXRowExpanded and
            AXRowCollapsed, its outline AXRowCountChanged (before, it had
            AXExpanded, which opened nothing, and said neither).
  font      Each style run names its face as an NSTextField's does: family
            .AppleSystemUIFont, AXFontName and AXVisibleName ("System Font
            Regular") from AppKit's font (before, family "Sans", no names).
  secure    The password field tells what an NSSecureTextField does and no
            more: its value as AppKit's mask, its selection (not settable),
            AXBoundsForRange inside its frame and AXReplaceRangeWithText
            (before, every text attribute, its bullets and a zero box).
  text      The entry and text view tell and take what an NSTextField's and
            NSTextView's do: AXSelectedText set types over the selection,
            the text view's AXSelectedTextRanges, AXVisibleCharacterRange,
            AXRTFForRange; the entry has AXConfirm (Return, not AXPress) and
            AXShowMenu, its context menu, which AXCancel closes (before,
            none of them).
  heading   The heading reads as text, as WebKit's does: its characters,
            strings and style runs, its value still its level (before, its
            title alone).

VoiceOver stays off. Both windows show on screen and take focus, so this
refuses to run unless the Mac has been idle (HIDIdleTime) for 20 minutes, or
has had no input since this survey's own typing (which resets HIDIdleTime)
ended in a run that began that way.
Needs this terminal to be allowed to control the computer; exits 2 if not.
"""
import argparse
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import time

HERE = pathlib.Path(__file__).resolve().parent
NAMES = [
    "Survey entry", "Survey text view", "Survey password", "Survey button", "Survey check",
    "Survey scale", "Survey spin", "One", "Two", "Survey drop down", "Survey combo",
    "Survey progress", "Survey", "Plain bold and struck end", "Survey tabs", "Tab one", "Tab two",
    "Survey list", "Survey tree", "Survey tab strip", "Alpha", "Beta",
]
# Attributes whose values differ by app or place, not by kind.
NOISY = {"AXPosition", "AXSize", "AXFrame", "AXWindow", "AXTopLevelUIElement", "AXParent",
         "AXIdentifier", "AXActivationPoint", "AXFocused", "AXVisibleCharacterRange"}


def idle_minutes():
    out = subprocess.run(["ioreg", "-c", "IOHIDSystem"], capture_output=True, text=True).stdout
    for line in out.splitlines():
        if "HIDIdleTime" in line:
            return int(line.split()[-1]) / 1e9 / 60
    return 0.


# When this survey's own typing last reached the Mac (it resets HIDIdleTime
# as a user's input would): input up to then is its own, so a run may follow
# without another 20 minutes, unless someone has touched it since.
OWN_INPUT = pathlib.Path(tempfile.gettempdir()) / "zgx_macos_ax_survey_own_input"


def may_show_windows():
    """Whether the Mac is idle: 20 minutes without input, or none since this
    survey's own typing ended (a run 20 minutes idle began the chain)."""
    idle = idle_minutes()
    if idle >= 20:
        return True, idle
    try:
        until = float(OWN_INPUT.read_text())
    except (OSError, ValueError):
        return False, idle
    return time.time() - idle * 60 <= until + 1, idle


ON_CI = False


def survey(binary, args, tool, mode="survey"):
    shown, idle = may_show_windows()
    if not shown and not ON_CI:
        sys.exit(f"the Mac has been idle {idle:.0f} min, not 20: windows would take a user's focus")
    app = subprocess.Popen([str(binary), *args], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        time.sleep(2)
        run = subprocess.run([str(tool), str(app.pid), mode], capture_output=True, text=True, timeout=300)
        if run.returncode == 3:
            sys.exit(2)
        if run.returncode != 0:
            sys.exit(f"ax_survey failed on {binary}: {run.returncode} {run.stderr}")
        report = json.loads(run.stdout)
        if report.get("own input until"):
            OWN_INPUT.write_text(str(report["own input until"]))
        return report
    finally:
        app.terminate()
        try:
            app.wait(timeout=10)
        except subprocess.TimeoutExpired:
            app.kill()


def named(report, name):
    for element in report["elements"]:
        attributes = element["attributes"]
        if name in (attributes.get("AXTitle"), attributes.get("AXDescription"), attributes.get("AXValue")):
            return element
    return None


def compare(appkit, zgx):
    for name in NAMES:
        a, z = named(appkit, name), named(zgx, name)
        print(f"\n== {name}")
        if a is None or z is None:
            print(f"   appkit: {a and a['label']}   zgx: {z and z['label']}")
            continue
        aa, za = a["attributes"], z["attributes"]
        for key in ("AXRole", "AXSubrole", "AXRoleDescription", "AXValue", "AXOrientation",
                    "AXMinValue", "AXMaxValue", "AXValueIncrement", "AXPlaceholderValue"):
            if aa.get(key) != za.get(key):
                print(f"   {key}: appkit {aa.get(key)!r}  zgx {za.get(key)!r}")
        only_a = sorted(set(aa) - set(za) - NOISY)
        only_z = sorted(set(za) - set(aa) - NOISY)
        if only_a:
            print(f"   attributes only AppKit has: {only_a}")
        if only_z:
            print(f"   attributes only zgx has: {only_z}")
        for key in ("settable", "parameterized", "actions"):
            sa, sz = set(a[key]), set(z[key])
            if sa != sz:
                print(f"   {key}: only AppKit {sorted(sa - sz)}  only zgx {sorted(sz - sa)}")
        ta, tz = a.get("text"), z.get("text")
        if ta or tz:
            for key in sorted(set(ta or {}) | set(tz or {})):
                va, vz = (ta or {}).get(key), (tz or {}).get(key)
                if key == "style runs":
                    va = [(r["range"], sorted(r["attributes"])) for r in va or []]
                    vz = [(r["range"], sorted(r["attributes"])) for r in vz or []]
                if va != vz:
                    print(f"   text {key}: appkit {va!r}\n   {' ' * (len(key) + 6)}zgx    {vz!r}")
    print("\n== steps (notifications heard)")
    zsteps = {s["step"]: s for s in zgx["steps"]}
    for step in appkit["steps"]:
        z = zsteps.get(step["step"], {})
        ha = sorted({h["notification"] for h in step.get("heard", [])})
        hz = sorted({h["notification"] for h in z.get("heard", [])})
        flag = "" if ha == hz else "  <- differs"
        print(f"   {step['step']}: appkit {ha} result {step.get('result')} | zgx {hz} result {z.get('result')}{flag}")
        if step["step"].startswith("type into"):
            # What each key's echo tells, in order, as VoiceOver hears it.
            for who, s in (("appkit", step), ("zgx", z)):
                print(f"     {who} (value after {s.get('value after')!r}):")
                for h in s.get("heard", []):
                    print(f"       {h['notification']} {h['element']} {h.get('value')!r} {h.get('selection')} {json.dumps(h.get('info'), sort_keys=True)}")
    compare_keys(appkit, zgx)


def told(step):
    return [h["notification"] + " @" + h["element"] for h in step.get("heard", [])]


def compare_keys(appkit, zgx):
    """Key by key in each field: the notifications told, the focus and its
    selection after, where zgx's differ from AppKit's."""
    for name, a in (appkit.get("keys") or {}).items():
        z = (zgx.get("keys") or {}).get(name, {})
        print(f"\n== keys in {name}")
        if a.get("error") or z.get("error"):
            print(f"   appkit {a.get('error')}  zgx {z.get('error')}")
            continue
        for sa, sz in zip(a["steps"], z.get("steps", [])):
            if told(sa) != told(sz) or sa.get("selection") != sz.get("selection") or sa.get("focused") != sz.get("focused"):
                print(f"   {sa['step']}: appkit {told(sa)} at {sa.get('focused')} {sa.get('selection')}")
                print(f"   {' ' * len(sa['step'])}  zgx    {told(sz)} at {sz.get('focused')} {sz.get('selection')}")
        print(f"   value after: appkit {a.get('value after')!r}  zgx {z.get('value after')!r}")
    # The list: what it and its rows are, then key by key the focus, the
    # rows it says are chosen and the notifications told.
    al, zl = appkit.get("list") or {}, zgx.get("list") or {}
    print("\n== Survey list")
    if al.get("error") or zl.get("error"):
        print(f"   appkit {al.get('error')}  zgx {zl.get('error')}")
    for who, report in (("appkit", al), ("zgx", zl)):
        for element in [report.get("list")] + list(report.get("rows") or [])[:2]:
            if element:
                print(f"   {who}: {element['label']} reads {element['reads']!r} actions {element['actions']}")
                print(f"   {' ' * len(who)}  {json.dumps(element['attributes'], sort_keys=True)}")
    for sa, sz in zip(al.get("steps", []), zl.get("steps", [])):
        def seen(s):
            return (s.get("focused reads"), s.get("focused selected"), s.get("AXSelectedRows"), s.get("AXSelectedChildren"))
        if told(sa) != told(sz) or seen(sa) != seen(sz):
            print(f"   {sa['step']}: appkit {told(sa)} at {sa.get('focused')} {seen(sa)}")
            print(f"   {' ' * len(sa['step'])}  zgx    {told(sz)} at {sz.get('focused')} {seen(sz)}")
    for name in ("Survey list", "Survey fruits", "Survey multi"):
        print(f"\n== {name}, key by key: the focused row and the rows chosen")
        za, zz = ((report.get("list") or {}).get("lists", {}).get(name, {}) for report in (appkit, zgx))
        if za.get("error") or zz.get("error"):
            print(f"   appkit {za.get('error')}  zgx {zz.get('error')}")
        for sa, sz in zip(za.get("steps", []), zz.get("steps", [])):
            def seen(s):
                return (s.get("focused reads"), sorted(s.get("chosen") or []))
            mark = "" if seen(sa) == seen(sz) else "   <- differs"
            print(f"   {sa['step']:12} appkit {seen(sa)}  zgx {seen(sz)}{mark}")
    for name in ("Survey tree", "Survey tab strip", "Survey scale", "Survey spin", "Survey drop down"):
        print(f"\n== {name}, key by key: focus, the focused element's state, and what is told")
        za, zz = ((report.get("controls") or {}).get(name, {}) for report in (appkit, zgx))
        if za.get("error") or zz.get("error"):
            print(f"   appkit {za.get('error')}  zgx {zz.get('error')}")
        for sa, sz in zip(za.get("steps", []), zz.get("steps", [])):
            def seen(s):
                return s.get("focused"), s.get("focused reads"), s.get("state")
            mark = "" if seen(sa) == seen(sz) else "   <- differs"
            print(f"   {sa['step']:14} appkit {seen(sa)}{mark}")
            print(f"   {'':14} zgx    {seen(sz)}")
            if told(sa) != told(sz):
                print(f"   {'':14} told: appkit {told(sa)}")
                print(f"   {'':14}       zgx    {told(sz)}")
    for mode in sorted(appkit.get("tabs") or {}):
        print(f"\n== Tab from the password field, keyboard navigation {mode}")
        for who, report in (("appkit", appkit), ("zgx", zgx)):
            walk = (report.get("tabs") or {}).get(mode, [])
            print(f"   {who}: " + ", ".join(str(t.get("focused")) for t in walk))


def check_stepper(zgx):
    spin = named(zgx, "Survey spin")
    failures = []
    if spin is None:
        return ["no stepper"]
    missing = {"AXIncrement", "AXDecrement"} - set(spin["actions"])
    if missing:
        failures.append(f"the stepper lacks {sorted(missing)}: {spin['actions']}")
    step = next(s for s in zgx["steps"] if s["step"] == "increment the stepper")
    heard = {h["notification"] for h in step.get("heard", [])}
    if str(step.get("value after")) != "4" or "AXValueChanged" not in heard:
        failures.append(f"incremented, the stepper is {step.get('value after')!r} and said {sorted(heard)}")
    # An NSStepper tells its number, no text: of the text attributes,
    # AXReplaceRangeWithText alone (as every element has it).
    text = (set(spin["parameterized"]) - {"AXReplaceRangeWithText"}) | (
        {"AXSelectedTextRange", "AXNumberOfCharacters", "AXSelectedText"} & set(spin["attributes"]))
    if text:
        failures.append(f"the stepper tells text: {sorted(text)}")
    return failures


def check_menu(zgx):
    steps = {s["step"]: s for s in zgx["steps"]}
    failures = []
    opened = {h["notification"] for h in steps["open the drop-down"].get("heard", [])}
    if "AXMenuOpened" not in opened:
        failures.append(f"the drop-down opened saying {sorted(opened)}, not AXMenuOpened")
    close = steps.get("close the drop-down", {})
    closed = {h["notification"] for h in close.get("heard", [])}
    if close.get("error") or close.get("result") != 0 or "AXMenuClosed" not in closed:
        failures.append(f"its menu's AXCancel: {close.get('error') or close.get('result')}, said {sorted(closed)}")
    for name, want in (("expand the combo box", True), ("collapse the combo box", False)):
        step = steps[name]
        if step.get("result") != 0 or step.get("expanded after") is not want:
            failures.append(f"{name}: result {step.get('result')}, AXExpanded {step.get('expanded after')!r}")
    return failures


def check_rows(zgx):
    steps = {s["step"]: s for s in zgx["steps"]}
    failures = []
    for name, said, want in (("expand the tree's row", "AXRowExpanded", True),
                             ("collapse the tree's row", "AXRowCollapsed", False)):
        step = steps.get(name, {})
        names = {h["notification"] for h in step.get("heard", [])}
        if step.get("error") or step.get("result") != 0 or said not in names or "AXRowCountChanged" not in names:
            failures.append(f"{name}: {step.get('error') or step.get('result')}, said {sorted(names)}, not {said} "
                            "and AXRowCountChanged")
        if step.get("disclosing after") is not want:
            failures.append(f"{name}: AXDisclosing {step.get('disclosing after')!r} after, not {want}")
    return failures


def check_font(zgx):
    """Every style run names its face as AppKit's text does: the system
    font's family, PostScript name and visible name (an NSTextField's run is
    `.AppleSystemUIFont`, `.AppleSystemUIFont`, "System Font Regular"). An
    empty label's run has none, as AppKit's has none."""
    failures = []
    runs = [run["attributes"].get("AXFont", {})
            for element in zgx["elements"]
            for run in (element.get("text") or {}).get("style runs", [])
            if run["attributes"].get("AXFont")]
    if not runs:
        return ["no style runs"]
    for font in runs:
        if (font.get("AXFontFamily") != ".AppleSystemUIFont"
                or not str(font.get("AXFontName", "")).startswith(".AppleSystemUIFont")
                or not str(font.get("AXVisibleName", "")).startswith("System Font")):
            failures.append(f"a run's AXFont is {font}")
    regular = {"AXFontName": ".AppleSystemUIFont", "AXVisibleName": "System Font Regular"}
    if not any(all(font.get(k) == v for k, v in regular.items()) for font in runs):
        failures.append(f"no run is the regular system font: {runs[:3]}")
    return failures


def check_secure(zgx):
    """The password field tells what an NSSecureTextField does: its value
    as AppKit's mask (a U+F79A a character), its selection (not settable),
    where a range shows (AXBoundsForRange, inside its frame) and
    AXReplaceRangeWithText; no characters, lines or runs."""
    field = named(zgx, "Survey password")
    if field is None:
        return ["no password field"]
    failures = []
    attributes = field["attributes"]
    told = {"AXNumberOfCharacters", "AXSelectedText", "AXInsertionPointLineNumber"} & set(attributes)
    if told:
        failures.append(f"it tells {sorted(told)}")
    if set(field["parameterized"]) != {"AXBoundsForRange", "AXReplaceRangeWithText"}:
        failures.append(f"its parameterized attributes are {field['parameterized']}")
    if "AXSelectedTextRange" in field["settable"]:
        failures.append("its selection is settable")
    value = attributes.get("AXValue") or ""
    if not value or set(value) != {"\uf79a"}:
        failures.append(f"its value is {value!r}, not AppKit's mask")
    step = next(s for s in zgx["steps"] if s["step"] == "focus the password")
    secure = step.get("secure", {})
    frame, first = secure.get("AXFrame") or {}, secure.get("AXBoundsForRange 0,1") or {}
    inside = (first.get("w", 0) > 0 and first.get("h", 0) > 0
              and frame.get("x", 0) <= first.get("x", -1) <= frame.get("x", 0) + frame.get("w", 0)
              and frame.get("y", 0) <= first.get("y", -1) <= frame.get("y", 0) + frame.get("h", 0))
    if not inside:
        failures.append(f"its first character is at {first}, not in its frame {frame}")
    return failures


def check_text(zgx):
    """The entry and text view tell and take what an NSTextField's and
    NSTextView's do: a settable AXSelectedText, the text view's
    AXSelectedTextRanges, AXVisibleCharacterRange, AXRTFForRange; the entry
    confirms (AXConfirm, not AXPress) and shows its context menu
    (AXShowMenu, which AXCancel closes)."""
    failures = []
    entry, view = named(zgx, "Survey entry"), named(zgx, "Survey text view")
    if entry is None or view is None:
        return ["no entry or text view"]
    for name, element, settable in (("entry", entry, {"AXSelectedText", "AXVisibleCharacterRange"}),
                                    ("text view", view, {"AXSelectedText", "AXSelectedTextRanges",
                                                         "AXVisibleCharacterRange"})):
        text = element.get("text") or {}
        if not settable <= set(element["settable"]):
            failures.append(f"the {name} can't set {sorted(settable - set(element['settable']))}")
        if text.get("AXVisibleCharacterRange") != [0, text.get("characters")]:
            failures.append(f"the {name}'s AXVisibleCharacterRange is {text.get('AXVisibleCharacterRange')}")
        if not str(text.get("AXRTFForRange 0,5") or "").endswith("bytes"):
            failures.append(f"the {name} has no AXRTFForRange: {text.get('AXRTFForRange 0,5')!r}")
    # Past a text's last line AppKit gives none, zgx [0,0]: AppKit calls
    # `accessibilityRangeForLine:`, whose range can't be none, and never the
    # legacy `accessibilityAttributeValue:forParameter:` (docs/validation.md).
    if (view.get("text") or {}).get("AXRangeForLine 1") != [20, 54]:
        failures.append(f"the text view's AXRangeForLine 1 is {(view.get('text') or {}).get('AXRangeForLine 1')}")
    if (view.get("text") or {}).get("AXSelectedTextRanges") is None:
        failures.append("the text view has no AXSelectedTextRanges")
    if not {"AXConfirm", "AXShowMenu"} <= set(entry["actions"]) or "AXPress" in entry["actions"]:
        failures.append(f"the entry's actions are {entry['actions']}")
    steps = {s["step"]: s for s in zgx["steps"]}
    typed = steps.get("type over the entry's first word", {})
    if typed.get("result") != 0 or not str(typed.get("value after", "")).startswith("Howdy world"):
        failures.append(f"typing over by AXSelectedText: {typed.get('result')}, {typed.get('value after')!r}")
    visible = steps.get("show the text view's end", {})
    if visible.get("result") != 0:
        failures.append(f"setting the text view's AXVisibleCharacterRange: {visible.get('error') or visible.get('result')}")
    ranges = steps.get("select in the text view by its ranges", {})
    if ranges.get("result") != 0 or ranges.get("selection after") != [6, 4]:
        failures.append(f"AXSelectedTextRanges set: {ranges.get('result')}, {ranges.get('selection after')}")
    shown = {h["notification"] for h in steps.get("show the entry's menu", {}).get("heard", [])}
    closed = steps.get("close the entry's menu", {})
    if "AXMenuOpened" not in shown or closed.get("result") != 0 or "AXMenuClosed" not in {
            h["notification"] for h in closed.get("heard", [])}:
        failures.append(f"the entry's menu: shown saying {sorted(shown)}, closed {closed.get('error') or closed.get('result')}")
    return failures


def check_heading(zgx):
    """The heading reads as text, as WebKit's heading's text does: its
    characters, strings and style runs (VoiceOver reads it a character or
    word at a time), its value still its level."""
    heading = next((e for e in zgx["elements"] if e["attributes"].get("AXRole") == "AXHeading"), None)
    if heading is None:
        return ["no heading"]
    failures = []
    title = str(heading["attributes"].get("AXTitle") or "")
    text = heading.get("text") or {}
    if text.get("characters") != len(title) or text.get("AXStringForRange 0,5") != title[:5]:
        failures.append(f"its text is {text.get('characters')} characters, {text.get('AXStringForRange 0,5')!r}, not {title!r}")
    if not text.get("style runs"):
        failures.append("it has no style runs")
    if heading["attributes"].get("AXValue") != 1:
        failures.append(f"its value is {heading['attributes'].get('AXValue')!r}, not its level 1")
    return failures


TEXT_PARAMETERIZED = {"AXAttributedStringForRange", "AXLineForIndex", "AXRTFForRange", "AXRangeForIndex",
                      "AXRangeForLine", "AXRangeForPosition", "AXStringForRange", "AXStyleRangeForIndex"}


def check_attributes(zgx):
    """No element tells what AppKit's controls leave out: an unknown
    subrole or orientation, empty bounds, a requirement it lacks, empty
    selected children or linked elements, a placeholder off a text field, a
    value it hasn't, text attributes off text; a button's, check box's or
    radio button's value and selection aren't settable."""
    failures = []
    for element in zgx["elements"]:
        a, name = element["attributes"], element["label"]
        spurious = []
        if a.get("AXSubrole") == "AXUnknown":
            spurious.append("AXSubrole AXUnknown")
        if a.get("AXOrientation") == "AXUnknownOrientation":
            spurious.append("AXUnknownOrientation")
        for key in ("AXMinValue", "AXMaxValue", "AXValue"):
            if key in a and a[key] is None and a.get("AXRole") not in ("AXTextField", "AXTextArea", "AXComboBox"):
                spurious.append(f"{key} None")
        if "AXRequired" in a and not a["AXRequired"]:
            spurious.append("AXRequired false")
        for key in ("AXSelectedChildren", "AXLinkedUIElements"):
            if key in a and not a[key]:
                spurious.append(f"{key} empty")
        # AppKit's own labels (an NSTextField, the title bar's) tell an empty one.
        if "AXPlaceholderValue" in a and a.get("AXRole") not in ("AXTextField", "AXComboBox", "AXStaticText") and not a["AXPlaceholderValue"]:
            spurious.append("AXPlaceholderValue")
        # A secure field tells no text, yet has AXBoundsForRange and
        # AXReplaceRangeWithText as an NSSecureTextField does (`secure`).
        if TEXT_PARAMETERIZED & set(element["parameterized"]) and not element.get("text") and a.get("AXRole") != "AXTextField":
            spurious.append("text parameterized attributes")
        if a.get("AXRole") in ("AXButton", "AXCheckBox", "AXRadioButton"):
            settable = {"AXValue", "AXSelected"} & set(element["settable"])
            if settable:
                spurious.append(f"settable {sorted(settable)}")
            if a.get("AXRole") == "AXRadioButton" and "AXSelected" in a:
                spurious.append("AXSelected")
        if spurious:
            failures.append(f"{name}: {', '.join(spurious)}")
    return failures


def check_values(zgx):
    """Values are AppKit's types: a check box's and radio button's state an
    integer (0 off, 1 on), not a boolean; a stepper's its number, not text."""
    failures = []
    for name, want in (("Survey check", (0, 1)), ("One", (1,)), ("Two", (0,))):
        element = named(zgx, name)
        value = element and element["attributes"].get("AXValue")
        if type(value) is not int or value not in want:
            failures.append(f"{name}'s value is {value!r}, not an integer in {want}")
    spin = named(zgx, "Survey spin")
    value = spin and spin["attributes"].get("AXValue")
    if type(value) not in (int, float) or value != 3:
        failures.append(f"the stepper's value is {value!r}, not the number 3")
    return failures


# Named by AXDescription (a label given from outside, as
# `setAccessibilityLabel` gives AppKit's) or by AXTitle (a control's own
# text), as AppKit's control of each kind is.
DESCRIBED = ["Survey entry", "Survey text view", "Survey password", "Survey scale", "Survey spin",
             "Survey drop down", "Survey combo", "Survey progress"]
TITLED = ["Survey button", "Survey check", "One", "Two"]


def check_names(zgx):
    """Each control is named where AppKit's control of its kind is: a text
    field, text view, slider, stepper, pop-up, combo box and progress
    indicator by AXDescription (no AXTitle); a button, check box and radio
    button by AXTitle."""
    failures = []
    for name in DESCRIBED + TITLED:
        element = named(zgx, name)
        if element is None:
            failures.append(f"no {name}")
            continue
        a = element["attributes"]
        want, other = ("AXDescription", "AXTitle") if name in DESCRIBED else ("AXTitle", "AXDescription")
        if a.get(want) != name or a.get(other):
            failures.append(f"{name}: AXTitle {a.get('AXTitle')!r}, AXDescription {a.get('AXDescription')!r}")
    return failures


def check_echo(zgx):
    """Typed keys are told as AppKit's field editor tells them: each key one
    AXValueChanged; in the entry one AXSelectedTextChanged with it, and none
    in the password field (an NSSecureTextField tells no selection)."""
    steps = {s["step"]: s for s in zgx["steps"]}
    failures = []
    for name, keys, selections, after in (
        ("type into the entry", 3, 3, "Howdy world. Second sentence here!a"),
        ("type into the password", 2, 0, None),
    ):
        step = steps.get(name, {})
        heard = [h["notification"] for h in step.get("heard", [])]
        told = (heard.count("AXValueChanged"), heard.count("AXSelectedTextChanged"))
        if step.get("error") or told != (keys, selections):
            failures.append(f"{name}: {keys} keys told {heard} {step.get('error') or ''}")
        if after is not None and step.get("value after") != after:
            failures.append(f"{name}: the value after is {step.get('value after')!r}")
    return failures


CHECKS = {"attributes": check_attributes, "echo": check_echo, "font": check_font, "names": check_names, "heading": check_heading, "menu": check_menu, "rows": check_rows, "secure": check_secure, "stepper": check_stepper,
          "text": check_text, "values": check_values}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("zgx", type=pathlib.Path, help="the atspi_text example")
    parser.add_argument("--output", type=pathlib.Path, required=True)
    parser.add_argument("--check", action="append", choices=sorted(CHECKS),
                        help="zgx alone, asserting this check (repeatable)")
    parser.add_argument("--on-ci", action="store_true", help="on CI's macOS runner: no idle check, both Tab modes")
    args = parser.parse_args()
    global ON_CI
    if args.on_ci and os.environ.get("CI") != "true":
        sys.exit("--on-ci is for CI's runner (CI=true): it changes the keyboard navigation setting")
    ON_CI = args.on_ci
    shown, idle = may_show_windows()
    if not shown and not ON_CI:
        sys.exit(f"the Mac has been idle {idle:.0f} min, not 20: windows would take a user's focus")
    args.output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        tool, reference = pathlib.Path(tmp) / "ax_survey", pathlib.Path(tmp) / "appkit_reference"
        for source, out in (("ax_survey.swift", tool), ("appkit_reference.swift", reference)):
            subprocess.run(["swiftc", "-O", str(HERE / "macos_ax_survey" / source), "-o", str(out)], check=True)
        appkit = None if args.check else survey(reference, ["60"], tool)
        zgx = survey(args.zgx, [], tool)
        for report, binary, extra in ((appkit, reference, ["60"]), (zgx, args.zgx, [])):
            if report is None:
                continue
            report["keys"] = survey(binary, extra, tool, "keys")["keys"]
            report["list"] = survey(binary, extra, tool, "list")["list"]
            report["controls"] = survey(binary, extra, tool, "controls")["controls"]
            report["tabs"] = {}
            for keyboard in ((0, 2) if ON_CI else (None,)):
                if keyboard is not None:
                    subprocess.run(["defaults", "write", "-g", "AppleKeyboardUIMode", "-int", str(keyboard)], check=True)
                report["tabs"][str(keyboard if keyboard is not None else "as set")] = survey(binary, extra, tool, "tabs")["tabs"]
    for name, report in (("appkit", appkit), ("zgx", zgx)):
        if report is not None:
            (args.output / f"{name}.json").write_text(json.dumps(report, indent=1, sort_keys=True))
    if args.check:
        failed = False
        for name in args.check:
            failures = CHECKS[name](zgx)
            print(f"{'FAIL' if failures else 'ok'}  {name}" + "".join(f"\n      {f}" for f in failures))
            failed |= bool(failures)
        sys.exit(1 if failed else 0)
    compare(appkit, zgx)


if __name__ == "__main__":
    main()
