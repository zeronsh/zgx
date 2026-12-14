#!/usr/bin/env python3
"""Survey what UI Automation, which Narrator reads, gets from an app's text
fields and controls: zgx's `atspi_text` example, Win32's own controls (the
common controls WinForms wraps: EDIT, BUTTON, SysTabControl32, the trackbar,
up-down and progress bar), WPF's (XAML's automation peers, which WinUI's
follow) or WinUI 3's text fields (`windows_uia_survey/winui`, built with
`dotnet build`), each with the same fields and names. The Windows
counterpart of `atspi_text_survey.py`.

  windows_uia_survey.py --app zgx --binary target/debug/examples/atspi_text.exe --output out/zgx
  windows_uia_survey.py --app win32 --output out/win32
  windows_uia_survey.py --app wpf --output out/wpf
  windows_uia_survey.py --app winui --binary path/to/WinuiSurvey.exe --output out/winui
  windows_uia_survey.py --compare out/zgx/survey.json out/win32/survey.json

Writes survey.json: the tree (control types, patterns, properties), per
field the events and the caret and selection after each key, and a Tab walk
over the controls. Opens windows on the desktop it runs on: CI's runner
(.github/workflows/uia-survey-windows.yml), not a desktop in use."""
import argparse
import json
import pathlib
import subprocess
import sys
import tempfile
import time

ENTRY = "Hello world. Second sentence here."
TEXT_VIEW = "First line of text.\nSecond line, which is a little longer than the first.\nThird."
FIELDS = ("Survey entry", "Survey text view", "Survey password")
# The rows of the lists typed into and choosing several, as zgx's example's.
FRUITS = ("Apple", "Apricot", "Avocado", "Banana", "Blackberry", "Blueberry", "Cherry", "Coconut", "Cranberry", "Date",
          "Dragonfruit", "Elderberry", "Fig", "Grape", "Guava", "Kiwi", "Lemon", "Lime", "Mango", "Melon", "Nectarine",
          "Orange", "Papaya", "Peach", "Pear", "Plum", "Quince", "Raspberry", "Strawberry", "Watermelon")
# Keys through the lists, the same on every platform's survey (Control is
# Command on macOS); "pause" lets type-ahead's search end, "type x" types.
LIST_KEYS = {
    "Survey list": ["pagedown", "pagedown", "pageup", "end", "pageup", "pageup", "home", "pageup", "end", "pagedown"],
    "Survey fruits": ["type b", "pause", "type b", "pause", "type b", "pause", "type cr", "pause", "type pe", "pause",
                      "type pear", "pause", "type z", "pause", "type m", "delete", "end", "delete", "home", "delete"],
    "Survey multi": ["shift+down", "shift+down", "shift+up", "ctrl+down", "ctrl+down", "ctrl+space", "shift+down",
                     "down", "shift+end", "shift+home", "ctrl+a", "home"],
}
# Each control through its keys, the same on every platform's survey: how
# it starts (a click on the named element, or focus given to the control)
# and the keys after. The menu bar starts in the entry; macOS has none.
CONTROL_KEYS = {
    "Survey tree": ("click", "Fruits", ["right", "right", "down", "down", "right", "down", "left", "left", "end", "home",
                                        "left"]),
    "Survey tab strip": ("click", "Alpha", ["right", "right", "right", "left", "end", "home"]),
    "Survey scale": ("focus", "Survey scale", ["right", "up", "pageup", "pagedown", "end", "home", "left"]),
    "Survey spin": ("focus", "Survey spin", ["up", "up", "down", "pageup", "pagedown", "end", "home"]),
    "Survey drop down": ("focus", "Survey drop down", ["down", "up", "alt+down", "down", "enter", "space", "escape"]),
    "Survey menu bar": ("click", "Survey entry", ["f10", "down", "down", "down", "right", "escape", "right", "escape",
                                                  "escape"]),
}
HERE = pathlib.Path(__file__).resolve().parent
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)

# Win32's controls, as WinForms makes them (its TextBox is an EDIT, its
# TabControl a SysTabControl32): each named by AccessibleName, which the
# controls' MSAA, and so UI Automation's proxies, give as their name.
WIN32 = r"""
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
[System.Windows.Forms.Application]::EnableVisualStyles()
$form = New-Object System.Windows.Forms.Form
$form.Text = 'Win32 text survey'
$form.ClientSize = New-Object System.Drawing.Size(1000, 760)
# The menu bar a Win32 window has (MainMenu: a real HMENU, as Notepad's).
$menus = New-Object System.Windows.Forms.MainMenu
$file = $menus.MenuItems.Add('File')
[void]$file.MenuItems.Add('New'); [void]$file.MenuItems.Add('Open')
$recent = $file.MenuItems.Add('Recent')
[void]$recent.MenuItems.Add('First'); [void]$recent.MenuItems.Add('Second')
$edit = $menus.MenuItems.Add('Edit')
[void]$edit.MenuItems.Add('Undo'); [void]$edit.MenuItems.Add('Redo')
$form.Menu = $menus
$form.StartPosition = 'Manual'
$form.Location = New-Object System.Drawing.Point(40, 20)
$panel = New-Object System.Windows.Forms.FlowLayoutPanel
$panel.FlowDirection = 'TopDown'; $panel.WrapContents = $false; $panel.Dock = 'Left'; $panel.Width = 460; $panel.Padding = 16
$form.Controls.Add($panel)
# Beside them, as zgx's example has them: list views (SysListView32) of
# rows 28 pixels tall in 168 (six show), where zgx's are: one chosen at a
# time, one typed into whose Delete removes the focused row, and one
# choosing several.
function List($name, $top, $rows, $multi) {
    $list = New-Object System.Windows.Forms.ListView
    $list.AccessibleName = $name
    $list.View = 'Details'; $list.HeaderStyle = 'None'; $list.FullRowSelect = $true; $list.MultiSelect = $multi
    $list.HideSelection = $false; $list.BorderStyle = 'None'
    $images = New-Object System.Windows.Forms.ImageList
    $images.ImageSize = New-Object System.Drawing.Size(1, 28)
    $list.SmallImageList = $images
    $list.Location = New-Object System.Drawing.Point(496, $top); $list.Size = New-Object System.Drawing.Size(200, 168)
    [void]$list.Columns.Add('Row', 176)
    foreach ($row in $rows) { [void]$list.Items.Add($row) }
    $form.Controls.Add($list)
    $list
}
$list = List 'Survey list' 16 (1..30 | ForEach-Object { "Row $_" }) $false
$fruits = List 'Survey fruits' 336 ('FRUITS' -split ',') $false
$fruits.Add_KeyDown({ param($s, $e) if ($e.KeyCode -eq 'Delete' -and $s.FocusedItem) { $s.Items.Remove($s.FocusedItem) } })
$multi = List 'Survey multi' 520 ('FRUITS' -split ',') $true
# A third column, as zgx's: a tree (SysTreeView32) of two closed branches
# and a leaf, and a strip of three tabs.
$tree = New-Object System.Windows.Forms.TreeView
$tree.AccessibleName = 'Survey tree'; $tree.HideSelection = $false; $tree.ItemHeight = 28
$tree.Location = New-Object System.Drawing.Point(736, 16); $tree.Size = New-Object System.Drawing.Size(200, 168)
foreach ($line in 'Fruits,Lychee,Persimmon', 'Vegetables,Carrot,Leek', 'Grains') {
    $branch = $line -split ','
    $node = $tree.Nodes.Add($branch[0])
    foreach ($leaf in ($branch | Select-Object -Skip 1)) { [void]$node.Nodes.Add($leaf) }
}
$form.Controls.Add($tree)
$strip = New-Object System.Windows.Forms.TabControl
$strip.AccessibleName = 'Survey tab strip'
$strip.Location = New-Object System.Drawing.Point(736, 200); $strip.Size = New-Object System.Drawing.Size(200, 80)
foreach ($name in 'Alpha', 'Beta', 'Gamma') {
    $page = New-Object System.Windows.Forms.TabPage
    $page.Text = $name
    [void]$strip.TabPages.Add($page)
}
$form.Controls.Add($strip)
function Add($control, $name, $width) {
    if ($name) { $control.AccessibleName = $name }
    if ($width) { $control.Width = $width }
    $panel.Controls.Add($control)
    $control
}
$heading = Add (New-Object System.Windows.Forms.Label) $null 200
$heading.Text = 'Survey'
$entry = Add (New-Object System.Windows.Forms.TextBox) 'Survey entry' 420
$entry.Text = 'ENTRY'
$view = Add (New-Object System.Windows.Forms.TextBox) 'Survey text view' 420
$view.Multiline = $true; $view.WordWrap = $true; $view.Height = 96
$view.Text = 'TEXT_VIEW'
$password = Add (New-Object System.Windows.Forms.TextBox) 'Survey password' 420
$password.UseSystemPasswordChar = $true; $password.Text = 'secret'
$button = Add (New-Object System.Windows.Forms.Button) $null 140
$button.Text = 'Survey button'
$check = Add (New-Object System.Windows.Forms.CheckBox) $null 200
$check.Text = 'Survey check'
$scale = Add (New-Object System.Windows.Forms.TrackBar) 'Survey scale' 300
$scale.Minimum = 0; $scale.Maximum = 100; $scale.Value = 40; $scale.TickStyle = 'None'
$spin = Add (New-Object System.Windows.Forms.NumericUpDown) 'Survey spin' 120
$spin.Minimum = 0; $spin.Maximum = 10; $spin.Value = 3
$one = Add (New-Object System.Windows.Forms.RadioButton) $null 200
$one.Text = 'One'; $one.Checked = $true
$two = Add (New-Object System.Windows.Forms.RadioButton) $null 200
$two.Text = 'Two'
$tabs = Add (New-Object System.Windows.Forms.TabControl) $null 300
$tabs.Height = 70
foreach ($name in 'Tab one', 'Tab two') {
    $page = New-Object System.Windows.Forms.TabPage
    $page.Text = $name
    $label = New-Object System.Windows.Forms.Label
    $label.Text = "$name page"
    $page.Controls.Add($label)
    [void]$tabs.TabPages.Add($page)
}
$drop = Add (New-Object System.Windows.Forms.ComboBox) 'Survey drop down' 160
$drop.DropDownStyle = 'DropDownList'; [void]$drop.Items.Add('Apple'); [void]$drop.Items.Add('Pear'); $drop.SelectedIndex = 0
$bar = Add (New-Object System.Windows.Forms.ProgressBar) 'Survey progress' 300
$bar.Value = 50
[System.Windows.Forms.Application]::Run($form)
"""

# WPF's controls, XAML's automation peers. The heading is a TextBlock at
# heading level 1 (AutomationProperties.HeadingLevel, .NET Framework 4.8);
# WPF has no spin button.
WPF = r"""
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase
$A = [System.Windows.Automation.AutomationProperties]
$window = New-Object System.Windows.Window
$window.Title = 'WPF text survey'; $window.Width = 1040; $window.Height = 850
$window.WindowStartupLocation = 'Manual'; $window.Left = 40; $window.Top = 20
$panel = New-Object System.Windows.Controls.StackPanel
$panel.Margin = 16; $panel.Width = 460
$outer = New-Object System.Windows.Controls.StackPanel
$outer.Orientation = 'Horizontal'
[void]$outer.Children.Add($panel)
# Beside them, as zgx's example has them: list views (XAML's ListView, whose
# peers WinUI's follow) of rows 28 pixels tall in 168 (six show): one
# chosen at a time, one typed into whose Delete removes the focused row,
# and one choosing several (Extended: Shift and Control as Explorer's).
$side = New-Object System.Windows.Controls.StackPanel
$side.Margin = 16
[void]$outer.Children.Add($side)
function List($name, $rows, $mode, $below) {
    $list = New-Object System.Windows.Controls.ListView
    $A::SetName($list, $name)
    $list.SelectionMode = $mode; $list.Width = 200; $list.Height = 168; $list.BorderThickness = 0; $list.Padding = 0
    $list.HorizontalAlignment = 'Left'; $list.Margin = "0,0,0,$below"
    foreach ($row in $rows) {
        $item = New-Object System.Windows.Controls.ListViewItem
        $item.Content = $row; $item.Height = 28; $item.Padding = 0
        [void]$list.Items.Add($item)
    }
    [void]$side.Children.Add($list)
    $list
}
$list = List 'Survey list' (1..30 | ForEach-Object { "Row $_" }) 'Single' 152
$fruits = List 'Survey fruits' ('FRUITS' -split ',') 'Single' 16
$fruits.Add_KeyDown({
    if ($_.Key -eq 'Delete') {
        $item = [System.Windows.Input.Keyboard]::FocusedElement
        if ($item -is [System.Windows.Controls.ListViewItem]) { $fruits.Items.Remove($item) }
    }
})
$multi = List 'Survey multi' ('FRUITS' -split ',') 'Extended' 0
# A third column, as zgx's: a tree of two closed branches and a leaf, and a
# strip of three tabs.
$third = New-Object System.Windows.Controls.StackPanel
$third.Margin = 16
[void]$outer.Children.Add($third)
$tree = New-Object System.Windows.Controls.TreeView
$A::SetName($tree, 'Survey tree'); $tree.Width = 200; $tree.Height = 168; $tree.HorizontalAlignment = 'Left'
foreach ($line in 'Fruits,Lychee,Persimmon', 'Vegetables,Carrot,Leek', 'Grains') {
    $branch = $line -split ','
    $node = New-Object System.Windows.Controls.TreeViewItem
    $node.Header = $branch[0]
    foreach ($leaf in ($branch | Select-Object -Skip 1)) {
        $child = New-Object System.Windows.Controls.TreeViewItem
        $child.Header = $leaf
        [void]$node.Items.Add($child)
    }
    [void]$tree.Items.Add($node)
}
[void]$third.Children.Add($tree)
$strip = New-Object System.Windows.Controls.TabControl
$A::SetName($strip, 'Survey tab strip'); $strip.Width = 200; $strip.Height = 80; $strip.Margin = '0,16,0,0'
$strip.HorizontalAlignment = 'Left'
foreach ($name in 'Alpha', 'Beta', 'Gamma') {
    $item = New-Object System.Windows.Controls.TabItem
    $item.Header = $name
    [void]$strip.Items.Add($item)
}
[void]$third.Children.Add($strip)
# The menu bar above them, as a WPF window has one (Menu docked at the top).
$menu = New-Object System.Windows.Controls.Menu
function MenuItem($parent, $header) {
    $item = New-Object System.Windows.Controls.MenuItem
    $item.Header = $header
    [void]$parent.Items.Add($item)
    $item
}
$file = MenuItem $menu 'File'
[void](MenuItem $file 'New'); [void](MenuItem $file 'Open')
$recent = MenuItem $file 'Recent'
[void](MenuItem $recent 'First'); [void](MenuItem $recent 'Second')
$edit = MenuItem $menu 'Edit'
[void](MenuItem $edit 'Undo'); [void](MenuItem $edit 'Redo')
$dock = New-Object System.Windows.Controls.DockPanel
[System.Windows.Controls.DockPanel]::SetDock($menu, 'Top')
[void]$dock.Children.Add($menu)
[void]$dock.Children.Add($outer)
$window.Content = $dock
function Add($control, $name, $width) {
    if ($name) { $A::SetName($control, $name) }
    if ($width) { $control.Width = $width }
    $control.HorizontalAlignment = 'Left'
    $control.Margin = '0,0,0,8'
    [void]$panel.Children.Add($control)
    $control
}
$heading = Add (New-Object System.Windows.Controls.TextBlock) $null $null
$heading.Text = 'Survey'; $heading.FontSize = 20
$level = [System.Windows.Automation.AutomationProperties].GetField('HeadingLevelProperty')
if ($level) { $heading.SetValue($level.GetValue($null), [Enum]::Parse($level.GetValue($null).PropertyType, 'Level1')) }
$entry = Add (New-Object System.Windows.Controls.TextBox) 'Survey entry' 420
$entry.Text = 'ENTRY'
$view = Add (New-Object System.Windows.Controls.TextBox) 'Survey text view' 420
$view.AcceptsReturn = $true; $view.TextWrapping = 'Wrap'; $view.Height = 96
$view.Text = 'TEXT_VIEW'
$password = Add (New-Object System.Windows.Controls.PasswordBox) 'Survey password' 420
$password.Password = 'secret'
$button = Add (New-Object System.Windows.Controls.Button) $null 140
$button.Content = 'Survey button'
$check = Add (New-Object System.Windows.Controls.CheckBox) $null $null
$check.Content = 'Survey check'
$scale = Add (New-Object System.Windows.Controls.Slider) 'Survey scale' 300
$scale.Minimum = 0; $scale.Maximum = 100; $scale.Value = 40; $scale.SmallChange = 1
$one = Add (New-Object System.Windows.Controls.RadioButton) $null $null
$one.Content = 'One'; $one.IsChecked = $true
$two = Add (New-Object System.Windows.Controls.RadioButton) $null $null
$two.Content = 'Two'
$tabs = Add (New-Object System.Windows.Controls.TabControl) $null 300
foreach ($name in 'Tab one', 'Tab two') {
    $item = New-Object System.Windows.Controls.TabItem
    $item.Header = $name
    $page = New-Object System.Windows.Controls.TextBlock
    $page.Text = "$name page"
    $item.Content = $page
    [void]$tabs.Items.Add($item)
}
$drop = Add (New-Object System.Windows.Controls.ComboBox) 'Survey drop down' 160
[void]$drop.Items.Add('Apple'); [void]$drop.Items.Add('Pear'); $drop.SelectedIndex = 0
$bar = Add (New-Object System.Windows.Controls.ProgressBar) 'Survey progress' 300
$bar.Height = 12; $bar.Minimum = 0; $bar.Maximum = 1; $bar.Value = .5
$app = New-Object System.Windows.Application
[void]$app.Run($window)
"""


def reference(source, text_view):
    """A reference app's script, its texts filled in (PowerShell's quoting)."""
    return (source.replace("'ENTRY'", "'" + ENTRY + "'").replace("'FRUITS'", "'" + ",".join(FRUITS) + "'")
            .replace("'TEXT_VIEW'", "'" + text_view.replace("\n", "' + \"`r`n\" + '") + "'"))


# What the managed UI Automation client of Windows PowerShell doesn't know
# (its property table predates them): read through UI Automation's COM
# client (comtypes), by id.
COM_PROPERTIES = {"heading_level": 30173, "position_in_set": 30152, "size_of_set": 30153, "level": 30154,
                  "full_description": 30159, "dialog": 30174}
HEADING_NONE = 80050  # HeadingLevel_None; HeadingLevel1 is 80051.


def com_tree(hwnd):
    """The control view as COM reads it, in the managed walk's order: per
    element its name and what COM_PROPERTIES, ControllerFor, DescribedBy and
    LabeledBy say."""
    import comtypes.client
    comtypes.client.GetModule("UIAutomationCore.dll")
    from comtypes.gen import UIAutomationClient as U
    uia = comtypes.client.CreateObject(U.CUIAutomation, interface=U.IUIAutomation)
    walker = uia.ControlViewWalker

    def describe(element):
        return f"{element.CurrentLocalizedControlType}:{element.CurrentName}" if element else None

    def elements(array):
        return [describe(array.GetElement(i)) for i in range(array.Length)] if array else []
    rows = []

    def visit(element, depth):
        row = dict(name=element.CurrentName or "")  # COM's empty name is None, the managed client's ""
        for key, id in COM_PROPERTIES.items():
            try:
                value = element.GetCurrentPropertyValue(id)
            except Exception as error:
                value = f"error: {error}"
            if key == "heading_level" and isinstance(value, int):
                value = value - HEADING_NONE or None
            row[key] = value
        for key, read in (("controller_for", lambda: elements(element.CurrentControllerFor)),
                          ("described_by", lambda: elements(element.CurrentDescribedBy)),
                          ("labeled_by", lambda: describe(element.CurrentLabeledBy))):
            try:
                row[key] = read()
            except Exception as error:
                row[key] = f"error: {error}"
        rows.append(row)
        if depth > 30:
            return
        child = walker.GetFirstChildElement(element)
        while child:
            visit(child, depth + 1)
            child = walker.GetNextSiblingElement(child)
    visit(uia.ElementFromHandle(hwnd), 0)
    return rows


class Uia:
    """The UI Automation client (windows_uia_survey.ps1): a command a line."""

    def __init__(self):
        self.process = subprocess.Popen(
            ["powershell", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", str(HERE / "windows_uia_survey.ps1")],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, encoding="utf-8", bufsize=1,
            creationflags=NO_WINDOW)

    def ask(self, command):
        self.process.stdin.write(command + "\n")
        self.process.stdin.flush()
        line = self.process.stdout.readline()
        if not line:
            raise RuntimeError("the UI Automation client quit: " + self.process.stderr.read()[-2000:])
        answer = json.loads(line)
        if isinstance(answer, dict) and "error" in answer:
            raise RuntimeError(f"{command}: {answer['error'][-1500:]}")
        return answer

    def close(self):
        try:
            self.process.stdin.write("quit\n")
            self.process.stdin.flush()
            self.process.wait(10)
        except Exception:
            self.process.kill()


def survey(args):
    import windows_input as win
    out = args.output
    out.mkdir(parents=True, exist_ok=True)
    if args.app == "zgx":
        command = [str(args.binary), "--smoke-test"]
    elif args.app == "winui":
        command = [str(args.binary), ENTRY, TEXT_VIEW]
    else:
        script = out / f"{args.app}.ps1"
        source = WIN32 if args.app == "win32" else WPF
        script.write_text(reference(source, TEXT_VIEW), encoding="utf-8-sig")
        command = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Sta", "-File", str(script)]
    log = (out / "application.log").open("w")
    # No console window: the reference apps' PowerShell would show one.
    app = subprocess.Popen(command, stdout=log, stderr=subprocess.STDOUT, creationflags=NO_WINDOW)
    uia = Uia()
    try:
        window = win.wait_window(app, 60)
        win.activate(window)
        hwnd = int(getattr(window, "value", window))
        uia.ask(f"listen {hwnd}")

        def tree():
            rows = uia.ask(f"tree {hwnd}")
            # The managed client walks through its own client-side proxies,
            # COM through UI Automation's, so the walks may differ: a row
            # takes the COM row of its name and the same occurrence of it.
            extra = {}
            for more in com_tree(hwnd):
                extra.setdefault(more["name"], []).append(more)
            seen = {}
            for row in rows:
                index = seen[row["name"]] = seen.get(row["name"], -1) + 1
                more = extra.get(row["name"], [])
                if index < len(more):
                    row.update((k, v) for k, v in more[index].items() if k != "name")
            missing = [n for n in seen if len(extra.get(n, [])) <= seen[n]]
            if missing:
                rows.append(dict(name="", control_type="survey", error="not in the COM walk: " + json.dumps(missing),
                                 com=sorted(extra, key=str)))
            return rows

        def find(name, rows=None):
            return next((row for row in rows or tree() if row["name"] == name), None)
        deadline = time.monotonic() + 30
        while not all(find(name) for name in FIELDS):
            if time.monotonic() > deadline:
                raise AssertionError("the survey's fields never showed: " + json.dumps([(r["control_type"], r["name"]) for r in tree()]))
            time.sleep(.5)
        time.sleep(1)
        uia.ask("drain")
        result = dict(app=args.app, tree=tree(), fields={}, tab=[])

        def settle(quiet=.5, limit=4.):
            """The events until none comes for `quiet` s."""
            got, last, deadline = [], time.monotonic(), time.monotonic() + limit
            while time.monotonic() < deadline:
                more = uia.ask("drain")
                if more:
                    got += more
                    last = time.monotonic()
                elif time.monotonic() - last > quiet:
                    break
                time.sleep(.05)
            return got

        def step(label, action):
            uia.ask("drain")
            action()
            events = settle()
            state = uia.ask("state")
            return dict(step=label, events=events[:60], **state)

        def click(row, x=None):
            left, top, width, height = row["rect"]
            win.activate(window)
            win.click(window, *win.to_client(window, left + (width // 2 if x is None else x), top + min(height // 2, 14)))

        for name in FIELDS:
            row = find(name)
            steps = [step("click", lambda row=row: click(row))]
            if not (steps[0].get("focused") or "").endswith(":" + name):
                # A click that missed its field: kept with where it went and
                # where the field was then, and clicked again.
                steps[0]["missed"] = dict(rect=row["rect"], now=(find(name) or {}).get("rect"))
                steps.append(step("click again", lambda: click(find(name))))
            keys = ["ctrl+home", "right", "right", "ctrl+right", "ctrl+right", "shift+right", "shift+right",
                    "shift+ctrl+right", "left", "end", ("type", "!"), "backspace"]
            if name == "Survey text view":
                keys += ["ctrl+home", "down", "down", "up", "shift+down", "end", "ctrl+end", "ctrl+home"]
            keys += ["ctrl+a", "home"]
            for k in keys:
                if isinstance(k, tuple):
                    steps.append(step("type " + k[1], lambda k=k: win.type_text(k[1])))
                else:
                    steps.append(step(k, lambda k=k: win.key(k)))
            result["fields"][name] = dict(node=find(name), steps=steps)
        # The list's rows through the keys, from a click on its first: where
        # focus is, what the list says is chosen (Selection) and what is told.
        result["list"] = dict(steps=[])
        # The first row, or the list's top where its rows have no name.
        first = find("Row 1") or find("Survey list")
        if first is not None:
            result["list"]["steps"].append(step("click", lambda: click(first, 40)))
            for k in ("down", "down", "end", "home", "pagedown", "up", "ctrl+down", "space"):
                result["list"]["steps"].append(step(k, lambda k=k: win.key(k)))
            result["list"]["list"] = find("Survey list")
            result["list"]["rows"] = [r for r in tree() if r["name"] in ("Row 1", "Row 2", "Row 30")]
        # Each list through LIST_KEYS, from a click on its first row: the
        # focused row and the rows chosen after each.
        result["lists"] = {}
        for name, first_row in (("Survey list", "Row 1"), ("Survey fruits", "Apple"), ("Survey multi", "Apple")):
            rows = tree()
            target = next((r for r in rows if r["name"] == name), None)
            if target is None:
                result["lists"][name] = dict(error="no " + name)
                continue
            # The list's own first row: inside its rectangle, by name.
            left, top, width, height = target["rect"]
            row = next((r for r in rows if r["name"] == first_row and r.get("rect")
                        and left <= r["rect"][0] < left + width and top <= r["rect"][1] < top + height), target)
            steps = [step("click", lambda row=row: click(row, 40))]
            for k in LIST_KEYS[name]:
                if k == "pause":
                    time.sleep(1.5)
                elif k.startswith("type "):
                    # Letter keys, as a user types them (a search's keys
                    # well inside its second).
                    steps.append(step(k, lambda k=k: win.key(*k[5:], delay=.08)))
                else:
                    steps.append(step(k, lambda k=k: win.key(k)))
            result["lists"][name] = dict(steps=steps)
        # Each control through CONTROL_KEYS: where focus is, what the focused
        # element is now (open or closed, chosen, its value) and what is told.
        result["controls"] = {}
        for name, (how, start, keys) in CONTROL_KEYS.items():
            target = find(start)
            if target is None:
                result["controls"][name] = dict(error="no " + start)
                continue
            if how == "click":
                steps = [step("click " + start, lambda target=target: click(target, 30))]
            else:
                steps = [step("focus " + start, lambda: uia.ask("focus " + start))]
            for k in keys:
                steps.append(step(k, lambda k=k: win.key(k)))
            # A menu or a drop-down left open closes before the next.
            win.key("escape")
            settle()
            result["controls"][name] = dict(steps=steps)
        # Over the controls, from the password field.
        click(find("Survey password"), 20)
        settle()
        for index in range(14):
            entry = step(f"Tab {index + 1}", lambda: win.key("tab"))
            result["tab"].append(entry)
            kind = (entry.get("focused") or ":").split(":")[0]
            if kind in ("CheckBox", "RadioButton"):
                result["tab"].append(step("space on " + entry["focused"], lambda: win.key("space")))
            if kind in ("Slider", "Spinner"):
                result["tab"].append(step("right on " + entry["focused"], lambda: win.key("right")))
        result["tree_after"] = tree()
        (out / "survey.json").write_text(json.dumps(result, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
        print("SURVEY written", out / "survey.json", flush=True)
    finally:
        uia.close()
        if app.poll() is None:
            app.kill()
        log.close()


# The controls compared, by name: the reference's own and zgx's alike.
COMPARED = ("Survey", "Survey entry", "Survey text view", "Survey password", "Survey button", "Survey check",
            "Survey scale", "Survey spin", "One", "Two", "Tab one", "Tab two", "Survey drop down", "Survey progress",
            "Survey list", "Row 1", "Row 2", "Survey tree", "Fruits", "Grains", "Survey tab strip", "Alpha", "Beta",
            "File", "Edit")
# What follows where focus and the pointer are, or where a window lies, not
# what a control is.
PASSING = {"focused", "rect", "offscreen", "depth", "automation_id", "class", "framework"}


def compare(zgx, other):
    """Where zgx's UI Automation element for each control differs."""
    them = other["app"]

    def named(survey, name):
        return next((n for n in survey["tree"] if n["name"] == name), None)
    for name in COMPARED:
        z, o = named(zgx, name), named(other, name)
        print(f"\n== {name}")
        if z is None or o is None:
            print(f"   zgx {z and z['control_type']}   {them} {o and o['control_type']}")
            continue
        for key in sorted((set(z) | set(o)) - PASSING):
            if z.get(key) != o.get(key):
                print(f"   {key}: zgx {z.get(key)!r}  {them} {o.get(key)!r}")

    def told(step):
        return [e["type"] + (f" {e['detail']}" if e.get("detail") not in (None, "") else "") + f" @{e['source']}"
                for e in step["events"]]
    for name in FIELDS:
        zs, os_ = (survey["fields"].get(name, {}).get("steps", []) for survey in (zgx, other))
        print(f"\n== keys in {name}")
        for survey_steps, who in ((zs, "zgx"), (os_, them)):
            for s in survey_steps:
                if "missed" in s:
                    print(f"   MISSED: {who}'s click went to {s.get('focused')}, the field at {s['missed']}")
        zs, os_ = ([s for s in steps if s["step"] != "click again"] for steps in (zs, os_))
        for a, b in zip(zs, os_):
            if told(a) != told(b) or a.get("selections") != b.get("selections") or a.get("focused") != b.get("focused"):
                print(f"   {a['step']}: zgx {told(a)} at {a.get('focused')} {a.get('selections')}")
                print(f"   {' ' * len(a['step'])}  {them} {told(b)} at {b.get('focused')} {b.get('selections')}")
        # What a screen reader reads from the caret after each key: the
        # character, word, line and paragraph it is in; and, from the first
        # step, the text's attributes and where words and lines start.
        print(f"\n== text reads in {name}: from the caret")

        def reads(s):
            r = s.get("reads")
            return r if isinstance(r, dict) else {"error": r}
        for a, b in zip(zs, os_):
            ra, rb = reads(a), reads(b)
            for unit in ("character", "word", "line", "paragraph"):
                ua, ub = ((r.get("units") or {}).get(unit) for r in (ra, rb))
                if ua != ub:
                    print(f"   {a['step']}: {unit} zgx {ua}  {them} {ub}")
        if zs and os_:
            ra, rb = reads(zs[0]), reads(os_[0])
            aa, ab = (r.get("attributes") if isinstance(r.get("attributes"), dict) else {} for r in (ra, rb))
            for key in sorted(set(aa) | set(ab)):
                if aa.get(key) != ab.get(key):
                    print(f"   attribute {key}: zgx {aa.get(key)!r}  {them} {ab.get(key)!r}")
            for key in ("word_starts", "line_starts", "error"):
                if ra.get(key) != rb.get(key):
                    print(f"   {key}: zgx {ra.get(key)}  {them} {rb.get(key)}")
    for name in LIST_KEYS:
        print(f"\n== {name}, key by key: the focused row and the rows chosen")
        zs, os_ = (((survey.get("lists") or {}).get(name) or {}).get("steps", []) for survey in (zgx, other))
        for a, b in zip(zs, os_):
            def seen(s):
                return ((s.get("focused") or ":").split(":", 1)[1], sorted((c or ":").split(":", 1)[1] for c in s.get("chosen") or []))
            mark = "" if seen(a) == seen(b) else "   <- differs"
            print(f"   {a['step']:12} zgx {seen(a)}  {them} {seen(b)}{mark}")
    print("\n== keys in Survey list")
    zs, os_ = ((survey.get("list") or {}).get("steps", []) for survey in (zgx, other))
    for a, b in zip(zs, os_):
        if told(a) != told(b) or a.get("focused") != b.get("focused") or a.get("chosen") != b.get("chosen"):
            print(f"   {a['step']}: zgx {told(a)} at {a.get('focused')} chosen {a.get('chosen')}")
            print(f"   {' ' * len(a['step'])}  {them} {told(b)} at {b.get('focused')} chosen {b.get('chosen')}")
    for name in CONTROL_KEYS:
        print(f"\n== {name}, key by key: focus, the focused element's state, and what is told")
        zs, os_ = (((survey.get("controls") or {}).get(name) or {}).get("steps", []) for survey in (zgx, other))
        if not zs or not os_:
            print(f"   zgx {((zgx.get('controls') or {}).get(name) or {}).get('error')}  "
                  f"{them} {((other.get('controls') or {}).get(name) or {}).get('error')}")
        for a, b in zip(zs, os_):
            def seen(s):
                return s.get("focused"), s.get("focused_state")
            mark = "" if seen(a) == seen(b) else "   <- differs"
            print(f"   {a['step']:14} zgx {seen(a)}{mark}")
            print(f"   {'':14} {them:3} {seen(b)}")
            if told(a) != told(b):
                print(f"   {'':14} told: zgx {told(a)}")
                print(f"   {'':14}       {them} {told(b)}")
    print("\n== Tab from the password field")
    for survey, who in ((zgx, "zgx"), (other, them)):
        print(f"   {who}: " + ", ".join(t.get("focused") or "none" for t in survey["tab"] if t["step"].startswith("Tab ")))


def main():
    if "--compare" in sys.argv:
        a, b = sys.argv[sys.argv.index("--compare") + 1:][:2]
        return compare(json.loads(pathlib.Path(a).read_text(encoding="utf-8")), json.loads(pathlib.Path(b).read_text(encoding="utf-8")))
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--app", choices=("zgx", "win32", "wpf", "winui"), required=True)
    parser.add_argument("--binary", type=pathlib.Path)
    parser.add_argument("--output", type=pathlib.Path, required=True)
    args = parser.parse_args()
    args.output = args.output.resolve()
    if args.app in ("zgx", "winui"):
        if not args.binary or not args.binary.is_file():
            parser.error(f"--app {args.app} needs --binary: the built atspi_text example, or WinuiSurvey.exe")
        args.binary = args.binary.resolve()
    sys.path.insert(0, str(HERE))
    survey(args)


if __name__ == "__main__":
    sys.exit(main())
