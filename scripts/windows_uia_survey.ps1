# UI Automation for scripts/windows_uia_survey.py: one command a line on
# stdin, one JSON line back for each.
#   tree <hwnd>    every element of the control view, with what a screen
#                  reader asks of it
#   listen <hwnd>  start keeping the window's events (and focus anywhere)
#   drain          the events kept since the last drain
#   state          the focused element, and its caret and selections
#   candidates     an input method's candidate lists showing: Windows 11's
#                  host and classic candidate windows, with their items
#   quit
# The client is C# (Add-Type): UI Automation calls event handlers on its
# own threads, where a PowerShell script block can't run.
$ErrorActionPreference = 'Stop'
Add-Type -ReferencedAssemblies UIAutomationClient, UIAutomationTypes, WindowsBase -TypeDefinition @'
using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Linq;
using System.Text;
using System.Windows.Automation;
using System.Windows.Automation.Text;

public static class UiaSurvey {
    static readonly ConcurrentQueue<string> events = new ConcurrentQueue<string>();
    static readonly System.Diagnostics.Stopwatch clock = System.Diagnostics.Stopwatch.StartNew();
    static AutomationElement root;

    // Properties the managed client has no field for, by id.
    static AutomationProperty Prop(int id) { return AutomationProperty.LookupById(id); }
    static readonly AutomationProperty HeadingLevel = Prop(30173);
    static readonly AutomationProperty PositionInSet = Prop(30152);
    static readonly AutomationProperty SizeOfSet = Prop(30153);
    static readonly AutomationProperty Level = Prop(30154);
    static readonly AutomationProperty FullDescription = Prop(30159);
    static readonly AutomationProperty IsDialog = Prop(30174);
    static readonly AutomationProperty DescribedBy = Prop(30105);
    static readonly AutomationProperty ControllerFor = Prop(30104);
    static readonly AutomationEvent LiveRegionChanged = AutomationEvent.LookupById(20024);
    // Told while typing by some controls: a notification to read
    // (UIA_NotificationEventId) and an edit's text changing as it is
    // composed (UIA_TextEdit_TextChangedEventId).
    static readonly AutomationEvent Notification = AutomationEvent.LookupById(20035);
    static readonly AutomationEvent TextEditTextChanged = AutomationEvent.LookupById(20032);

    public static string Json(object value) {
        if (value == null) return "null";
        if (value is string) {
            var s = (string)value;
            var b = new StringBuilder("\"");
            foreach (var c in s) {
                if (c == '"' || c == '\\') { b.Append('\\').Append(c); }
                else if (c < 0x20) { b.AppendFormat("\\u{0:x4}", (int)c); }
                else b.Append(c);
            }
            return b.Append('"').ToString();
        }
        if (value is bool) return ((bool)value) ? "true" : "false";
        if (value is int || value is long) return value.ToString();
        if (value is double) {
            var d = (double)value;
            return double.IsNaN(d) || double.IsInfinity(d) ? "null" : d.ToString("R", System.Globalization.CultureInfo.InvariantCulture);
        }
        if (value is IDictionary<string, object>) {
            return "{" + string.Join(",", ((IDictionary<string, object>)value).Select(p => Json(p.Key) + ":" + Json(p.Value))) + "}";
        }
        if (value is System.Collections.IEnumerable) {
            var items = new List<string>();
            foreach (var item in (System.Collections.IEnumerable)value) items.Add(Json(item));
            return "[" + string.Join(",", items) + "]";
        }
        return Json(value.ToString());
    }

    public static string Describe(AutomationElement e) {
        if (e == null) return null;
        try {
            var c = e.Current;
            return c.ControlType.ProgrammaticName.Replace("ControlType.", "") + ":" + c.Name;
        } catch (Exception) { return "?"; }
    }

    static object Try(Func<object> f) {
        try { return f(); } catch (Exception error) { return "error: " + error.GetType().Name; }
    }

    static object Names(object value) {
        var list = value as AutomationElement[];
        if (list == null) return null;
        return list.Select(Describe).ToList();
    }

    // Where `range` starts and ends in its document, in characters.
    static List<object> Offsets(TextPatternRange document, TextPatternRange range) {
        var before = document.Clone();
        before.MoveEndpointByRange(TextPatternRangeEndpoint.End, range, TextPatternRangeEndpoint.Start);
        int start = before.GetText(-1).Length;
        return new List<object> { start, start + range.GetText(-1).Length };
    }

    static object Clip(string s) { return s == null || s.Length <= 40 ? s : s.Substring(0, 40) + "..."; }

    // An attribute's value, or what stands for none: mixed, not supported.
    static object Attribute(TextPatternRange range, AutomationTextAttribute a) {
        var v = range.GetAttributeValue(a);
        if (v == TextPattern.MixedAttributeValue) return "mixed";
        if (v == AutomationElement.NotSupported) return "unsupported";
        if (v == null || v is double || v is int || v is bool || v is string) return v;
        return v.ToString();
    }

    static readonly AutomationTextAttribute[] Attributes = {
        TextPattern.FontNameAttribute, TextPattern.FontSizeAttribute, TextPattern.FontWeightAttribute,
        TextPattern.IsItalicAttribute, TextPattern.ForegroundColorAttribute, TextPattern.BackgroundColorAttribute,
        TextPattern.IsReadOnlyAttribute, TextPattern.CultureAttribute, TextPattern.HorizontalTextAlignmentAttribute,
        TextPattern.IsHiddenAttribute, TextPattern.UnderlineStyleAttribute, TextPattern.StrikethroughStyleAttribute };

    // What a screen reader reads from the caret (the selection's start, as
    // the managed client has no TextPattern2 caret): the character, word,
    // line and paragraph it is in, as offsets and text, and the attributes
    // of the character there; and where each word and line starts.
    static Dictionary<string, object> TextReads(TextPattern t) {
        var r = new Dictionary<string, object>();
        var document = t.DocumentRange;
        var selection = t.GetSelection();
        if (selection.Length == 0) return r;
        var at = selection[0].Clone();
        at.MoveEndpointByRange(TextPatternRangeEndpoint.End, at, TextPatternRangeEndpoint.Start);
        var units = new Dictionary<string, object>();
        foreach (var unit in new[] { TextUnit.Character, TextUnit.Word, TextUnit.Line, TextUnit.Paragraph }) {
            var range = at.Clone();
            units[unit.ToString().ToLowerInvariant()] = Try(() => {
                range.ExpandToEnclosingUnit(unit);
                var o = Offsets(document, range);
                return new List<object> { o[0], o[1], Clip(range.GetText(-1)) };
            });
        }
        r["units"] = units;
        r["attributes"] = Try(() => {
            var range = at.Clone();
            range.ExpandToEnclosingUnit(TextUnit.Character);
            var d = new Dictionary<string, object>();
            foreach (var a in Attributes)
                d[a.ProgrammaticName.Replace("TextPatternIdentifiers.", "").Replace("Attribute", "")] = Try(() => Attribute(range, a));
            return d;
        });
        foreach (var unit in new[] { TextUnit.Word, TextUnit.Line }) {
            r[unit.ToString().ToLowerInvariant() + "_starts"] = Try(() => {
                var walk = document.Clone();
                walk.MoveEndpointByRange(TextPatternRangeEndpoint.End, walk, TextPatternRangeEndpoint.Start);
                var starts = new List<object>();
                for (int i = 0; i < 24; i++) {
                    starts.Add(Offsets(document, walk)[0]);
                    if (walk.Move(unit, 1) == 0) break;
                }
                return starts;
            });
        }
        return r;
    }

    public static Dictionary<string, object> Info(AutomationElement e) {
        var c = e.Current;
        var r = new Dictionary<string, object>();
        r["control_type"] = c.ControlType.ProgrammaticName.Replace("ControlType.", "");
        r["localized_type"] = c.LocalizedControlType;
        r["name"] = c.Name;
        r["automation_id"] = c.AutomationId;
        r["class"] = c.ClassName;
        r["framework"] = c.FrameworkId;
        r["help"] = c.HelpText;
        r["item_status"] = c.ItemStatus;
        r["accelerator"] = c.AcceleratorKey;
        r["access_key"] = c.AccessKey;
        r["password"] = c.IsPassword;
        r["enabled"] = c.IsEnabled;
        r["keyboard_focusable"] = c.IsKeyboardFocusable;
        r["focused"] = c.HasKeyboardFocus;
        r["offscreen"] = c.IsOffscreen;
        r["content"] = c.IsContentElement;
        var labeled = c.LabeledBy;
        r["labeled_by"] = labeled == null ? null : Describe(labeled);
        r["controller_for"] = Try(() => Names(e.GetCurrentPropertyValue(ControllerFor, true)));
        r["described_by"] = Try(() => Names(e.GetCurrentPropertyValue(DescribedBy, true)));
        r["heading_level"] = Try(() => { var v = e.GetCurrentPropertyValue(HeadingLevel, true); return v == AutomationElement.NotSupported ? null : v.ToString(); });
        foreach (var p in new[] { Tuple.Create("position_in_set", PositionInSet), Tuple.Create("size_of_set", SizeOfSet), Tuple.Create("level", Level), Tuple.Create("full_description", FullDescription), Tuple.Create("dialog", IsDialog) }) {
            var prop = p.Item2;
            r[p.Item1] = Try(() => { var v = e.GetCurrentPropertyValue(prop, true); return v == AutomationElement.NotSupported ? null : v; });
        }
        var rect = c.BoundingRectangle;
        r["rect"] = rect.IsEmpty ? null : new List<object> { (int)rect.X, (int)rect.Y, (int)rect.Width, (int)rect.Height };
        r["patterns"] = e.GetSupportedPatterns().Select(p => p.ProgrammaticName.Replace("PatternIdentifiers.Pattern", "")).OrderBy(n => n).ToList();
        object pattern;
        if (e.TryGetCurrentPattern(ValuePattern.Pattern, out pattern)) {
            var v = (ValuePattern)pattern;
            r["value"] = Try(() => v.Current.Value);
            r["read_only"] = Try(() => v.Current.IsReadOnly);
        }
        if (e.TryGetCurrentPattern(RangeValuePattern.Pattern, out pattern)) {
            var v = (RangeValuePattern)pattern;
            r["range"] = Try(() => new List<object> { v.Current.Minimum, v.Current.Value, v.Current.Maximum, v.Current.SmallChange, v.Current.LargeChange, v.Current.IsReadOnly });
        }
        if (e.TryGetCurrentPattern(TogglePattern.Pattern, out pattern)) {
            r["toggle"] = Try(() => ((TogglePattern)pattern).Current.ToggleState.ToString());
        }
        if (e.TryGetCurrentPattern(SelectionItemPattern.Pattern, out pattern)) {
            var v = (SelectionItemPattern)pattern;
            r["selected"] = Try(() => v.Current.IsSelected);
            r["selection_container"] = Try(() => Describe(v.Current.SelectionContainer));
        }
        if (e.TryGetCurrentPattern(SelectionPattern.Pattern, out pattern)) {
            var v = (SelectionPattern)pattern;
            r["selection"] = Try(() => v.Current.GetSelection().Select(Describe).ToList());
            r["multiple"] = Try(() => v.Current.CanSelectMultiple);
        }
        if (e.TryGetCurrentPattern(ExpandCollapsePattern.Pattern, out pattern)) {
            r["expand_collapse"] = Try(() => ((ExpandCollapsePattern)pattern).Current.ExpandCollapseState.ToString());
        }
        if (e.TryGetCurrentPattern(TextPattern.Pattern, out pattern)) {
            var t = (TextPattern)pattern;
            r["text"] = Try(() => t.DocumentRange.GetText(-1));
            r["text_selection"] = Try(() => t.SupportedTextSelection.ToString());
        }
        return r;
    }

    public static string Tree(long hwnd) {
        var start = AutomationElement.FromHandle(new IntPtr(hwnd));
        var walker = TreeWalker.ControlViewWalker;
        var rows = new List<object>();
        Action<AutomationElement, int> visit = null;
        visit = (e, depth) => {
            var row = Info(e);
            row["depth"] = depth;
            rows.Add(row);
            if (depth > 30) return;
            for (var child = walker.GetFirstChild(e); child != null; child = walker.GetNextSibling(child)) visit(child, depth + 1);
        };
        visit(start, 0);
        return Json(rows);
    }

    static void Keep(string kind, AutomationElement source, object detail) {
        var row = new Dictionary<string, object>();
        row["t"] = clock.ElapsedMilliseconds;
        // Unix milliseconds: ordered among events another client keeps.
        row["at"] = DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
        row["type"] = kind;
        row["source"] = Describe(source);
        row["detail"] = detail;
        events.Enqueue(Json(row));
    }

    public static string Listen(long hwnd) {
        root = AutomationElement.FromHandle(new IntPtr(hwnd));
        Automation.AddAutomationFocusChangedEventHandler((s, a) => Keep("focus", s as AutomationElement, null));
        foreach (var ev in new[] {
            TextPattern.TextSelectionChangedEvent, TextPattern.TextChangedEvent, SelectionItemPattern.ElementSelectedEvent,
            SelectionItemPattern.ElementAddedToSelectionEvent, SelectionItemPattern.ElementRemovedFromSelectionEvent,
            SelectionPattern.InvalidatedEvent, InvokePattern.InvokedEvent, AutomationElement.ToolTipOpenedEvent,
            AutomationElement.MenuOpenedEvent, AutomationElement.MenuClosedEvent, LiveRegionChanged, Notification,
            TextEditTextChanged }.Where(ev => ev != null)) {
            var kind = (ev.ProgrammaticName ?? ("event " + ev.Id)).Replace("Identifiers.", ".").Replace("Event", "");
            Automation.AddAutomationEventHandler(ev, root, TreeScope.Subtree, (s, a) => Keep(kind, s as AutomationElement, null));
        }
        Automation.AddStructureChangedEventHandler(root, TreeScope.Subtree,
            (s, a) => Keep("structure", s as AutomationElement, ((StructureChangedEventArgs)a).StructureChangeType.ToString()));
        Automation.AddAutomationPropertyChangedEventHandler(root, TreeScope.Subtree,
            (s, a) => {
                var p = (AutomationPropertyChangedEventArgs)a;
                Keep("property:" + (p.Property.ProgrammaticName ?? p.Property.Id.ToString()).Split('.').Last().Replace("Property", ""), s as AutomationElement,
                     p.NewValue == null ? null : (p.NewValue is AutomationElement[] ? Names(p.NewValue) : p.NewValue.ToString()));
            },
            new[] {
                ValuePattern.ValueProperty, RangeValuePattern.ValueProperty, TogglePattern.ToggleStateProperty,
                SelectionItemPattern.IsSelectedProperty, ExpandCollapsePattern.ExpandCollapseStateProperty,
                AutomationElement.NameProperty, AutomationElement.HelpTextProperty, AutomationElement.IsEnabledProperty,
                ControllerFor, AutomationElement.ItemStatusProperty }.Where(p => p != null).ToArray());
        return "{\"listening\":true}";
    }

    // Keyboard focus to the first element named `name`, as a person's Tab
    // or click would put it there.
    public static string Focus(string name) {
        var e = root.FindFirst(TreeScope.Descendants, new PropertyCondition(AutomationElement.NameProperty, name));
        if (e == null) return "{\"error\":\"no " + name + "\"}";
        e.SetFocus();
        return "{\"focused\":true}";
    }

    public static string Drain() {
        var rows = new List<string>();
        string row;
        while (events.TryDequeue(out row)) rows.Add(row);
        return "[" + string.Join(",", rows) + "]";
    }

    // Windows 11 draws an input method's candidates in TextInputHost's
    // "Windows Input Experience" window; older ones in classic windows.
    static readonly string[] CandidateClasses = {
        "Microsoft.IME.UIManager.CandidateWindow.Host", "Microsoft.IME.CandidateWindow.View", "IME", "MSCTFIME UI" };

    public static string Candidates() {
        var found = new List<object>();
        var walker = TreeWalker.ControlViewWalker;
        for (var top = walker.GetFirstChild(AutomationElement.RootElement); top != null; top = walker.GetNextSibling(top)) {
            string name, cls;
            try { name = top.Current.Name; cls = top.Current.ClassName; } catch (Exception) { continue; }
            if (name != "Windows Input Experience" && Array.IndexOf(CandidateClasses, cls) < 0) continue;
            var r = new Dictionary<string, object>();
            r["window"] = name; r["class"] = cls;
            var rect = top.Current.BoundingRectangle;
            r["rect"] = rect.IsEmpty ? null : new List<object> { (int)rect.X, (int)rect.Y, (int)rect.Width, (int)rect.Height };
            r["offscreen"] = top.Current.IsOffscreen;
            var lists = top.FindAll(TreeScope.Descendants, new PropertyCondition(AutomationElement.ControlTypeProperty, ControlType.List));
            r["lists"] = lists.Cast<AutomationElement>().Select(l => {
                var lr = l.Current.BoundingRectangle;
                var d = new Dictionary<string, object>();
                d["name"] = l.Current.Name;
                d["rect"] = lr.IsEmpty ? null : new List<object> { (int)lr.X, (int)lr.Y, (int)lr.Width, (int)lr.Height };
                d["items"] = l.FindAll(TreeScope.Children, Condition.TrueCondition).Cast<AutomationElement>()
                    .Take(9).Select(i => (object)i.Current.Name).ToList();
                return (object)d;
            }).ToList();
            found.Add(r);
        }
        return Json(found);
    }

    public static string State() {
        var r = new Dictionary<string, object>();
        AutomationElement focused = null;
        try { focused = AutomationElement.FocusedElement; } catch (Exception) { }
        r["focused"] = Describe(focused);
        object pattern;
        if (focused != null && focused.TryGetCurrentPattern(TextPattern.Pattern, out pattern)) {
            var t = (TextPattern)pattern;
            r["selections"] = Try(() => {
                var document = t.DocumentRange;
                return t.GetSelection().Select(s => (object)Offsets(document, s)).ToList();
            });
            // Where each selection shows (a caret's box is its line's height).
            r["selection_rects"] = Try(() => t.GetSelection().Select(s => (object)s.GetBoundingRectangles()
                .Select(b => (object)new List<object> { (int)b.X, (int)b.Y, (int)b.Width, (int)b.Height }).ToList()).ToList());
            r["text"] = Try(() => t.DocumentRange.GetText(-1));
            r["reads"] = Try(() => TextReads(t));
        }
        if (focused != null && focused.TryGetCurrentPattern(ValuePattern.Pattern, out pattern)) {
            r["value"] = Try(() => ((ValuePattern)pattern).Current.Value);
        }
        // What the list focus is in (or is) says is chosen: the nearest
        // element with the Selection pattern, and whether the focused one is.
        if (focused != null && focused.TryGetCurrentPattern(SelectionItemPattern.Pattern, out pattern)) {
            r["focused_selected"] = Try(() => ((SelectionItemPattern)pattern).Current.IsSelected);
        }
        // What the focused control is now: open or closed, chosen, its value.
        if (focused != null) {
            var info = Try(() => Info(focused)) as Dictionary<string, object>;
            if (info != null) {
                var now = new Dictionary<string, object>();
                foreach (var k in new[] { "expand_collapse", "selected", "range", "toggle", "value", "position_in_set", "size_of_set", "level" })
                    if (info.ContainsKey(k) && info[k] != null) now[k] = info[k];
                r["focused_state"] = now;
            }
        }
        for (var e = focused; e != null; e = Try(() => TreeWalker.RawViewWalker.GetParent(e)) as AutomationElement) {
            if (e.TryGetCurrentPattern(SelectionPattern.Pattern, out pattern)) {
                var v = (SelectionPattern)pattern;
                r["chosen"] = Try(() => v.Current.GetSelection().Select(Describe).ToList());
                r["chosen_in"] = Describe(e);
                break;
            }
            if (e == root) break;
        }
        return Json(r);
    }
}
'@
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
[Console]::InputEncoding = [System.Text.Encoding]::UTF8
while ($true) {
    $line = [Console]::In.ReadLine()
    if ($null -eq $line -or $line -eq 'quit') { break }
    $command, $argument = $line.Split(' ', 2)
    try {
        $out = switch ($command) {
            'tree' { [UiaSurvey]::Tree([long]$argument) }
            'listen' { [UiaSurvey]::Listen([long]$argument) }
            'drain' { [UiaSurvey]::Drain() }
            'state' { [UiaSurvey]::State() }
            'focus' { [UiaSurvey]::Focus($argument) }
            'candidates' { [UiaSurvey]::Candidates() }
            default { '{"error":"unknown command"}' }
        }
    } catch {
        $out = '{"error":' + [UiaSurvey]::Json($_.Exception.ToString()) + '}'
    }
    [Console]::Out.WriteLine($out)
    [Console]::Out.Flush()
}
