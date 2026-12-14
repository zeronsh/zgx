// What VoiceOver gets of a running app's window, as JSON, for comparing
// zgx's with AppKit's (`macos_ax_survey.py`): every element's attributes
// (names, values, which are settable), parameterized attributes and
// actions; each text's characters, lines, selection, style runs and
// bounds through the parameterized attributes VoiceOver reads; then the
// notifications each of a few steps raises (focus, a selection, an edit,
// a press, an increment), done through accessibility as VoiceOver does
// them, and the echo of a few keys typed. With `keys`, real keys in each
// field instead (arrows, by word and line, selecting, typing, deleting),
// with the focused element, its selection and the notifications after each;
// with `tabs`, the focus after each Tab from the password field; with
// `list`, a click on the list's first row and keys through its rows, with
// the focused row, the rows the list says are chosen and the notifications
// after each. Keys are posted to the app's process alone; the click goes
// through the window server (CI's runner only).
//
//     swiftc -O scripts/macos_ax_survey/ax_survey.swift -o /tmp/ax_survey
//     /tmp/ax_survey <pid> [survey|keys|tabs]
//
// Exits 3 when this process may not use other apps' accessibility.
import AppKit
import ApplicationServices

let arguments = CommandLine.arguments
guard (2...3).contains(arguments.count), let pid = pid_t(arguments[1]) else {
    FileHandle.standardError.write("usage: ax_survey <pid> [survey|keys|tabs|list|controls]\n".data(using: .utf8)!)
    exit(2)
}
let mode = arguments.count == 3 ? arguments[2] : "survey"
guard ["survey", "keys", "tabs", "list", "controls"].contains(mode) else { exit(2) }
guard AXIsProcessTrusted() else { exit(3) }
let app = AXUIElementCreateApplication(pid)
AXUIElementSetMessagingTimeout(app, 5)

func attribute(_ element: AXUIElement, _ name: String) -> AnyObject? {
    var value: AnyObject?
    return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
}
func parameterized(_ element: AXUIElement, _ name: String, _ parameter: AnyObject) -> AnyObject? {
    var value: AnyObject?
    return AXUIElementCopyParameterizedAttributeValue(element, name as CFString, parameter, &value) == .success
        ? value : nil
}
func range(_ location: Int, _ length: Int) -> AXValue {
    var r = CFRange(location: location, length: length)
    return AXValueCreate(.cfRange, &r)!
}
func describe(_ value: AnyObject?, depth: Int = 0) -> Any {
    guard let value else { return NSNull() }
    if let text = value as? String { return text }
    if let number = value as? NSNumber { return number }
    if CFGetTypeID(value) == AXValueGetTypeID() {
        let ax = value as! AXValue
        switch AXValueGetType(ax) {
        case .cfRange:
            var r = CFRange(); AXValueGetValue(ax, .cfRange, &r); return [r.location, r.length]
        case .cgPoint:
            var p = CGPoint(); AXValueGetValue(ax, .cgPoint, &p); return ["x": p.x, "y": p.y]
        case .cgSize:
            var s = CGSize(); AXValueGetValue(ax, .cgSize, &s); return ["w": s.width, "h": s.height]
        case .cgRect:
            var r = CGRect(); AXValueGetValue(ax, .cgRect, &r)
            return ["x": r.origin.x, "y": r.origin.y, "w": r.size.width, "h": r.size.height]
        default: return "AXValue"
        }
    }
    if CFGetTypeID(value) == AXUIElementGetTypeID() {
        let element = value as! AXUIElement
        return "<" + label(element) + ">"
    }
    if CFGetTypeID(value) == CGColor.typeID {
        let color = value as! CGColor
        return (color.components ?? []).map { Double(Int($0 * 255 + 0.5)) }
    }
    if let list = value as? [AnyObject] {
        if depth > 2 || list.count > 40 { return "[\(list.count) items]" }
        return list.map { describe($0, depth: depth + 1) }
    }
    if let dict = value as? [String: AnyObject] {
        if depth > 3 { return "{\(dict.count) keys}" }
        return dict.mapValues { describe($0, depth: depth + 1) }
    }
    if let url = value as? URL { return url.absoluteString }
    return String(describing: type(of: value))
}
func label(_ element: AXUIElement) -> String {
    let role = attribute(element, kAXRoleAttribute) as? String ?? "?"
    let name = (attribute(element, kAXTitleAttribute) as? String).flatMap { $0.isEmpty ? nil : $0 }
        ?? (attribute(element, kAXDescriptionAttribute) as? String).flatMap { $0.isEmpty ? nil : $0 }
        ?? ""
    return name.isEmpty ? role : "\(role) \(name)"
}
func names(_ element: AXUIElement) -> [String] {
    var list: CFArray?
    return AXUIElementCopyAttributeNames(element, &list) == .success ? (list as? [String] ?? []) : []
}
func parameterizedNames(_ element: AXUIElement) -> [String] {
    var list: CFArray?
    return AXUIElementCopyParameterizedAttributeNames(element, &list) == .success ? (list as? [String] ?? []) : []
}
func actions(_ element: AXUIElement) -> [String] {
    var list: CFArray?
    return AXUIElementCopyActionNames(element, &list) == .success ? (list as? [String] ?? []) : []
}

/// A text's style runs: each run of AXAttributedStringForRange's
/// attributes, as VoiceOver reads them for "read text attributes".
func styleRuns(_ element: AXUIElement, _ count: Int) -> [[String: Any]] {
    guard count > 0,
          let attributed = parameterized(element, "AXAttributedStringForRange", range(0, min(count, 400)))
              as? NSAttributedString
    else { return [] }
    var runs: [[String: Any]] = []
    attributed.enumerateAttributes(in: NSRange(location: 0, length: attributed.length)) { attrs, r, _ in
        var described: [String: Any] = [:]
        for (key, value) in attrs { described[key.rawValue] = describe(value as AnyObject) }
        runs.append(["range": [r.location, r.length], "attributes": described])
    }
    return runs
}

func text(_ element: AXUIElement) -> [String: Any]? {
    guard let count = attribute(element, kAXNumberOfCharactersAttribute) as? Int else { return nil }
    var out: [String: Any] = ["characters": count]
    for name in ["AXSelectedTextRange", "AXVisibleCharacterRange", "AXInsertionPointLineNumber",
                 "AXSelectedText", "AXSelectedTextRanges"] {
        out[name] = describe(attribute(element, name))
    }
    let asks: [(String, String, AnyObject)] = [
        ("AXStringForRange 0,5", "AXStringForRange", range(0, 5)),
        ("AXLineForIndex 25", "AXLineForIndex", 25 as NSNumber),
        ("AXRangeForLine 1", "AXRangeForLine", 1 as NSNumber),
        ("AXRangeForIndex 7", "AXRangeForIndex", 7 as NSNumber),
        ("AXStyleRangeForIndex 7", "AXStyleRangeForIndex", 7 as NSNumber),
        ("AXBoundsForRange 0,1", "AXBoundsForRange", range(0, 1)),
        ("AXRTFForRange 0,5", "AXRTFForRange", range(0, 5)),
    ]
    for (key, name, parameter) in asks {
        let value = parameterized(element, name, parameter)
        out[key] = value is Data ? "\((value as! Data).count) bytes" : describe(value)
    }
    out["style runs"] = styleRuns(element, count)
    return out
}

var elements: [[String: Any]] = []
var byName: [String: AXUIElement] = [:]
func survey(_ element: AXUIElement, path: String) {
    guard elements.count < 700 else { return }
    var out: [String: Any] = ["path": path, "label": label(element)]
    var attributes: [String: Any] = [:]
    var settable: [String] = []
    for name in names(element) where name != kAXChildrenAttribute && name != "AXChildrenInNavigationOrder" {
        attributes[name] = describe(attribute(element, name))
        var can = DarwinBoolean(false)
        if AXUIElementIsAttributeSettable(element, name as CFString, &can) == .success, can.boolValue {
            settable.append(name)
        }
    }
    out["attributes"] = attributes
    out["settable"] = settable.sorted()
    out["parameterized"] = parameterizedNames(element).sorted()
    out["actions"] = actions(element)
    if let text = text(element) { out["text"] = text }
    elements.append(out)
    for key in [kAXTitleAttribute, kAXDescriptionAttribute] {
        if let name = attribute(element, key) as? String, !name.isEmpty, byName[name] == nil {
            byName[name] = element
        }
    }
    let children = attribute(element, kAXChildrenAttribute) as? [AXUIElement] ?? []
    for (index, child) in children.enumerated() {
        survey(child, path: "\(path)/\(index)")
    }
}

// The window, once it shows.
var window: AXUIElement?
for _ in 0..<100 {
    if let windows = attribute(app, kAXWindowsAttribute) as? [AXUIElement], let first = windows.first {
        window = first
        break
    }
    Thread.sleep(forTimeInterval: 0.1)
}
guard let window else {
    FileHandle.standardError.write("no window\n".data(using: .utf8)!)
    exit(4)
}
Thread.sleep(forTimeInterval: 1)
survey(window, path: "window")

// Notifications, for each step.
var heard: [[String: Any]] = []
// The element the last AXMenuOpened came from, as VoiceOver takes the open
// menu.
var openedMenu: AXUIElement?
// While typing, what the element tells as each notification arrives.
var readOnNotice = false
// With each notification's userInfo: what AppKit tells VoiceOver of an
// edit or a selection move (AXTextStateChangeType, AXTextChangeValues,
// AXTextSelectionDirection, AXTextSelectionGranularity).
let callback: AXObserverCallbackWithInfo = { _, element, notification, info, _ in
    if notification as String == "AXMenuOpened" { openedMenu = element }
    var entry: [String: Any] = ["notification": notification as String, "element": label(element)]
    if let info = info as? [String: AnyObject], !info.isEmpty {
        entry["info"] = info.mapValues { describe($0) }
    }
    if readOnNotice {
        entry["value"] = describe(attribute(element, kAXValueAttribute))
        entry["selection"] = describe(attribute(element, "AXSelectedTextRange"))
    }
    heard.append(entry)
}
var observer: AXObserver?
AXObserverCreateWithInfoCallback(pid, callback, &observer)
let notifications = [
    kAXFocusedUIElementChangedNotification, kAXFocusedWindowChangedNotification,
    kAXValueChangedNotification, kAXSelectedTextChangedNotification,
    kAXSelectedChildrenChangedNotification, kAXSelectedRowsChangedNotification,
    kAXLayoutChangedNotification, kAXCreatedNotification, kAXUIElementDestroyedNotification,
    kAXTitleChangedNotification, kAXMenuOpenedNotification, kAXMenuClosedNotification,
    kAXRowCountChangedNotification, kAXRowExpandedNotification, kAXRowCollapsedNotification,
    kAXResizedNotification, kAXMovedNotification,
    "AXExpandedChanged", "AXAnnouncementRequested", "AXElementBusyChanged",
    "AXLiveRegionChanged", "AXInvalidStatusChanged",
]
var registered: [String] = []
if let observer {
    for name in notifications
    where AXObserverAddNotification(observer, app, name as CFString, nil) == .success {
        registered.append(name)
    }
    CFRunLoopAddSource(CFRunLoopGetCurrent(), AXObserverGetRunLoopSource(observer), .defaultMode)
}
func pump(_ seconds: Double) {
    CFRunLoopRunInMode(.defaultMode, seconds, false)
}
pump(0.5)
heard.removeAll()

var steps: [[String: Any]] = []
func step(_ name: String, _ target: String, _ body: (AXUIElement) -> AXError) {
    guard let element = byName[target] else {
        steps.append(["step": name, "error": "no element named \(target)"])
        return
    }
    heard.removeAll()
    openedMenu = nil
    let result = body(element)
    pump(0.8)
    var out: [String: Any] = ["step": name, "result": result.rawValue, "heard": heard]
    out["value after"] = describe(attribute(element, kAXValueAttribute))
    if let range = attribute(element, "AXSelectedTextRange") { out["selection after"] = describe(range) }
    steps.append(out)
}
func set(_ name: String, _ value: AnyObject) -> (AXUIElement) -> AXError {
    { AXUIElementSetAttributeValue($0, name as CFString, value) }
}
func perform(_ action: String) -> (AXUIElement) -> AXError {
    { AXUIElementPerformAction($0, action as CFString) }
}

// Keys, as a user's reach the app: posted to its process alone. When the
// last went is reported, so the next run's idle check can tell them from a
// user's (they reset HIDIdleTime).
var ownInputUntil = 0.0
func key(_ code: CGKeyCode, _ text: String?, _ flags: CGEventFlags = []) {
    // Arrows carry the numeric pad and function flags, as a keyboard's do;
    // Home, End, Page Up and Page Down the function flag.
    let arrow: CGEventFlags = (123...126).contains(code) ? [.maskNumericPad, .maskSecondaryFn]
        : [115, 116, 119, 121].contains(code) ? [.maskSecondaryFn] : []
    for down in [true, false] {
        guard let event = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down) else { continue }
        event.flags = flags.union(arrow)
        if let text {
            let units = Array(text.utf16)
            event.keyboardSetUnicodeString(stringLength: units.count, unicodeString: units)
        }
        event.postToPid(pid)
    }
    ownInputUntil = Date().timeIntervalSince1970
}

func surveySteps() {
step("focus the entry", "Survey entry", set(kAXFocusedAttribute, kCFBooleanTrue))
step("select the entry's first word", "Survey entry", set("AXSelectedTextRange", range(0, 5)))
step("set the entry's value", "Survey entry",
     set(kAXValueAttribute, "Hello world. Second sentence here!" as NSString))
step("type over the entry's first word", "Survey entry", { element in
    _ = AXUIElementSetAttributeValue(element, "AXSelectedTextRange" as CFString, range(0, 5))
    return AXUIElementSetAttributeValue(element, "AXSelectedText" as CFString, "Howdy" as NSString)
})
step("confirm the entry", "Survey entry", perform(kAXConfirmAction))
step("focus the text view", "Survey text view", set(kAXFocusedAttribute, kCFBooleanTrue))
step("move the text view's caret", "Survey text view", set("AXSelectedTextRange", range(25, 0)))
step("show the text view's end", "Survey text view", set("AXVisibleCharacterRange", range(70, 10)))
step("select in the text view by its ranges", "Survey text view",
     set("AXSelectedTextRanges", [range(6, 4)] as CFArray))
step("focus the password", "Survey password", set(kAXFocusedAttribute, kCFBooleanTrue))
// What a focused secure field tells of its text: its frame, and where its
// first character and all of it are.
if let password = byName["Survey password"] {
    let count = (attribute(password, kAXValueAttribute) as? String)?.utf16.count ?? 0
    steps[steps.count - 1]["secure"] = [
        "AXFrame": describe(attribute(password, "AXFrame")),
        "AXBoundsForRange 0,1": describe(parameterized(password, "AXBoundsForRange", range(0, 1))),
        "AXBoundsForRange all": describe(parameterized(password, "AXBoundsForRange", range(0, count))),
        "AXStringForRange 0,1": describe(parameterized(password, "AXStringForRange", range(0, 1))),
        "AXNumberOfCharacters": describe(attribute(password, kAXNumberOfCharactersAttribute)),
    ]
}
step("press the check box", "Survey check", perform(kAXPressAction))
step("increment the slider", "Survey scale", perform(kAXIncrementAction))
step("increment the stepper", "Survey spin", perform(kAXIncrementAction))
step("press radio Two", "Two", perform(kAXPressAction))
step("set the combo box's value", "Survey combo", set(kAXValueAttribute, "Oslo" as NSString))
step("expand the combo box", "Survey combo", set("AXExpanded", kCFBooleanTrue))
if let combo = byName["Survey combo"] { steps[steps.count - 1]["expanded after"] = describe(attribute(combo, "AXExpanded")) }
step("collapse the combo box", "Survey combo", set("AXExpanded", kCFBooleanFalse))
if let combo = byName["Survey combo"] { steps[steps.count - 1]["expanded after"] = describe(attribute(combo, "AXExpanded")) }
step("expand the tree's row", "Fruits", set("AXDisclosing", kCFBooleanTrue))
if let row = byName["Fruits"] { steps[steps.count - 1]["disclosing after"] = describe(attribute(row, "AXDisclosing")) }
step("collapse the tree's row", "Fruits", set("AXDisclosing", kCFBooleanFalse))
if let row = byName["Fruits"] { steps[steps.count - 1]["disclosing after"] = describe(attribute(row, "AXDisclosing")) }
// Close what opened: Escape's AXCancel on the open menu.
// The open menu: the one AXMenuOpened told of, `owner`'s child (AppKit's
// drop-down's), or the focused item's ancestor, looked for until it shows.
func openMenu(_ owner: String) -> (AXUIElement?, [String]) {
    if let openedMenu { return (openedMenu, []) }
    let children = byName[owner].flatMap { attribute($0, kAXChildrenAttribute) as? [AXUIElement] } ?? []
    if let child = children.first(where: { attribute($0, kAXRoleAttribute) as? String == kAXMenuRole }) {
        return (child, [])
    }
    var walked: [String] = []
    var at = attribute(app, kAXFocusedUIElementAttribute).map { $0 as! AXUIElement }
    for _ in 0..<8 {
        guard let element = at else { break }
        walked.append(label(element))
        if attribute(element, kAXRoleAttribute) as? String == kAXMenuRole { return (element, walked) }
        at = attribute(element, kAXParentAttribute).map { $0 as! AXUIElement }
    }
    return (nil, walked)
}
func closeMenu(_ name: String, _ owner: String) {
    var (menu, walked) = openMenu(owner)
    for _ in 0..<10 where menu == nil {
        pump(0.2)
        (menu, walked) = openMenu(owner)
    }
    guard let menu else {
        steps.append(["step": name, "error": "no open menu: focus \(walked)"])
        return
    }
    heard.removeAll()
    let result = AXUIElementPerformAction(menu, kAXCancelAction as CFString)
    pump(0.8)
    var out: [String: Any] = ["step": name, "heard": heard, "result": result.rawValue,
                              "menu actions": actions(menu)]
    if let element = byName[owner] { out["expanded after"] = describe(attribute(element, "AXExpanded")) }
    steps.append(out)
}

step("show the entry's menu", "Survey entry", perform(kAXShowMenuAction))
closeMenu("close the entry's menu", "Survey entry")
step("open the drop-down", "Survey drop down", perform(kAXPressAction))
closeMenu("close the drop-down", "Survey drop down")

// Typing, as a user's keys reach a field: what each key's echo tells
// (AXValueChanged's userInfo: AXTextEditType typing, the text it inserted
// or deleted), which VoiceOver speaks.
func typed(_ name: String, _ target: String, _ keys: [(CGKeyCode, String?)]) {
    guard let element = byName[target] else {
        steps.append(["step": name, "error": "no element named \(target)"])
        return
    }
    _ = AXUIElementSetAttributeValue(element, kAXFocusedAttribute as CFString, kCFBooleanTrue)
    pump(0.5)
    let count = (attribute(element, kAXValueAttribute) as? String)?.utf16.count ?? 0
    _ = AXUIElementSetAttributeValue(element, "AXSelectedTextRange" as CFString, range(count, 0))
    pump(0.3)
    heard.removeAll()
    readOnNotice = true
    for (code, text) in keys {
        key(code, text)
        pump(0.2)
    }
    pump(0.8)
    readOnNotice = false
    steps.append(["step": name, "heard": heard, "value after": describe(attribute(element, kAXValueAttribute))])
}
// Virtual key codes: 0 is A, 11 B, 51 Delete (backspace).
typed("type into the entry", "Survey entry", [(0, "a"), (11, "b"), (51, nil)])
typed("type into the password", "Survey password", [(0, "a"), (51, nil)])
}

// The focused element: its name, and its selection if it has one.
func focusedNow() -> [String: Any] {
    guard let focused = attribute(app, kAXFocusedUIElementAttribute) else { return ["focused": NSNull()] }
    let element = focused as! AXUIElement
    var out: [String: Any] = ["focused": label(element)]
    if let range = attribute(element, "AXSelectedTextRange") { out["selection"] = describe(range) }
    return out
}
// Runs the loop until no notification comes for `quiet` s, or `limit` s.
func settle(quiet: Double = 0.3, limit: Double = 2) {
    let end = Date().addingTimeInterval(limit)
    var last = (count: heard.count, at: Date())
    while Date() < end {
        pump(0.05)
        if heard.count != last.count {
            last = (heard.count, Date())
        } else if Date().timeIntervalSince(last.at) > quiet {
            break
        }
    }
}

// Virtual key codes: 123 left, 124 right, 125 down, 126 up, 48 Tab, 49
// space, 51 Delete, 18 the 1 key ("!" with Shift).
let keyCodes: [String: CGKeyCode] = ["left": 123, "right": 124, "down": 125, "up": 126, "tab": 48, "space": 49,
                                     "delete": 51, "home": 115, "pageup": 116, "end": 119, "pagedown": 121,
                                     "fwddelete": 117, "return": 36, "escape": 53, "f10": 109]
/// A key by its name: "shift+opt+right", "cmd+a", "type !".
func press(_ name: String) {
    if name.hasPrefix("type ") {
        let text = String(name.dropFirst(5))
        key(text == "!" ? 18 : 0, text, text == "!" ? .maskShift : [])
        return
    }
    var flags: CGEventFlags = []
    let parts = name.split(separator: "+").map(String.init)
    for modifier in parts.dropLast() {
        flags.insert(["cmd": .maskCommand, "opt": .maskAlternate, "shift": .maskShift,
                      "ctrl": .maskControl][modifier]!)
    }
    let last = parts.last!
    if let code = keyCodes[last] {
        key(code, nil, flags)
    } else {
        key(0, last, flags)  // "a": the A key
    }
}
func keyStep(_ name: String) -> [String: Any] {
    heard.removeAll()
    press(name)
    settle()
    var out = focusedNow()
    out["step"] = name
    out["heard"] = heard
    return out
}

// Real keys in each field, as the Windows survey presses them, in macOS's
// bindings: by word with Option, to a line's end with Command+Right, the
// text's start and end with Command+Up and Down.
func keySteps() -> [String: Any] {
    var fields: [String: Any] = [:]
    for name in ["Survey entry", "Survey text view", "Survey password"] {
        guard let element = byName[name] else {
            fields[name] = ["error": "no element named \(name)"]
            continue
        }
        heard.removeAll()
        let result = AXUIElementSetAttributeValue(element, kAXFocusedAttribute as CFString, kCFBooleanTrue)
        settle()
        var focus = focusedNow()
        focus["step"] = "focus"
        focus["result"] = result.rawValue
        focus["heard"] = heard
        var steps: [[String: Any]] = [focus]
        var keys = ["cmd+up", "right", "right", "opt+right", "opt+right", "shift+right", "shift+right",
                    "shift+opt+right", "left", "cmd+right", "type !", "delete"]
        if name == "Survey text view" {
            keys += ["cmd+up", "down", "down", "up", "shift+down", "cmd+right", "cmd+down", "cmd+up"]
        }
        keys += ["cmd+a", "left"]
        for k in keys { steps.append(keyStep(k)) }
        fields[name] = ["steps": steps, "value after": describe(attribute(element, kAXValueAttribute))]
    }
    return fields
}

// Tab from the password field: where the focus goes, 14 times.
func tabSteps() -> [[String: Any]] {
    guard let password = byName["Survey password"] else { return [["error": "no password field"]] }
    _ = AXUIElementSetAttributeValue(password, kAXFocusedAttribute as CFString, kCFBooleanTrue)
    settle()
    var walk: [[String: Any]] = [focusedNow()]
    for _ in 0..<14 {
        var out = keyStep("tab")
        out.removeValue(forKey: "heard")
        walk.append(out)
    }
    return walk
}

/// What a row reads as: its title or description, else the first text in it.
func reads(_ element: AXUIElement, depth: Int = 0) -> String {
    for key in [kAXTitleAttribute, kAXDescriptionAttribute, kAXValueAttribute] {
        if let name = attribute(element, key) as? String, !name.isEmpty { return name }
    }
    guard depth < 4 else { return "" }
    for child in attribute(element, kAXChildrenAttribute) as? [AXUIElement] ?? [] {
        let text = reads(child, depth: depth + 1)
        if !text.isEmpty { return text }
    }
    return ""
}
/// The list's rows as AX has them: a table's AXRows, else its children.
func rowsOf(_ list: AXUIElement) -> [AXUIElement] {
    if let rows = attribute(list, kAXRowsAttribute) as? [AXUIElement], !rows.isEmpty { return rows }
    if let children = attribute(list, kAXChildrenAttribute) as? [AXUIElement] { return children }
    return []
}
/// The list named `name`: the element of that name, or the table inside it
/// (an NSScrollView named as its table).
func surveyList(_ name: String = "Survey list") -> AXUIElement? {
    guard var list = byName[name] else { return nil }
    if attribute(list, kAXRoleAttribute) as? String == kAXScrollAreaRole,
       let inner = (attribute(list, kAXChildrenAttribute) as? [AXUIElement])?.first(where: {
           [kAXTableRole, kAXListRole, kAXOutlineRole].contains(attribute($0, kAXRoleAttribute) as? String ?? "")
       }) {
        list = inner
    }
    return list
}
func rowDescription(_ element: AXUIElement) -> [String: Any] {
    var out: [String: Any] = ["label": label(element), "reads": reads(element)]
    var attributes: [String: Any] = [:]
    for name in names(element) where name != kAXChildrenAttribute && !NOISY_ATTRIBUTES.contains(name) {
        attributes[name] = describe(attribute(element, name))
    }
    out["attributes"] = attributes
    out["actions"] = actions(element)
    return out
}
let NOISY_ATTRIBUTES: Set<String> = ["AXPosition", "AXSize", "AXFrame", "AXWindow", "AXTopLevelUIElement",
                                     "AXParent", "AXChildrenInNavigationOrder", "AXVisibleChildren",
                                     "AXRows", "AXVisibleRows", "AXColumns", "AXVisibleColumns"]
/// A click at the middle of `element`'s first 40 points, the app in front.
func click(_ element: AXUIElement) {
    NSRunningApplication(processIdentifier: pid)?.activate(options: [])
    pump(0.5)
    guard let position = describe(attribute(element, kAXPositionAttribute)) as? [String: CGFloat],
          let size = describe(attribute(element, kAXSizeAttribute)) as? [String: CGFloat] else { return }
    let point = CGPoint(x: position["x"]! + min(size["w"]! / 2, 40), y: position["y"]! + size["h"]! / 2)
    for type in [CGEventType.leftMouseDown, .leftMouseUp] {
        CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: point, mouseButton: .left)?
            .post(tap: .cghidEventTap)
        pump(0.05)
    }
    ownInputUntil = Date().timeIntervalSince1970
}
func listSteps() -> [String: Any] {
    guard let list = surveyList() else { return ["error": "no element named Survey list"] }
    var out: [String: Any] = ["list": rowDescription(list)]
    out["rows"] = rowsOf(list).prefix(3).map(rowDescription)
    func chosen() -> [String: Any] {
        var state: [String: Any] = [:]
        for key in ["AXSelectedRows", "AXSelectedChildren"] {
            if let rows = attribute(list, key) as? [AXUIElement] { state[key] = rows.map { reads($0) } }
        }
        if let focused = attribute(app, kAXFocusedUIElementAttribute) {
            let element = focused as! AXUIElement
            state["focused reads"] = reads(element)
            state["focused selected"] = describe(attribute(element, kAXSelectedAttribute))
        }
        return state
    }
    // Each list through the keys the other platforms' surveys press
    // (windows_uia_survey.py's LIST_KEYS), Control as Command: the focused
    // element, the rows chosen after each.
    let keys: [(String, [String])] = [
        ("Survey list", ["pagedown", "pagedown", "pageup", "end", "pageup", "pageup", "home", "pageup", "end",
                         "pagedown"]),
        ("Survey fruits", ["type b", "pause", "type b", "pause", "type b", "pause", "type cr", "pause", "type pe",
                           "pause", "type pear", "pause", "type z", "pause", "type m", "delete", "end", "delete",
                           "home", "delete"]),
        ("Survey multi", ["shift+down", "shift+down", "shift+up", "ctrl+down", "ctrl+down", "ctrl+space",
                          "shift+down", "down", "shift+end", "shift+home", "ctrl+a", "home"]),
    ]
    var lists: [String: Any] = [:]
    for (name, presses) in keys {
        // Its first row by its name (a grid's header row comes before).
        let firstName = name == "Survey list" ? "Row 1" : "Apple"
        guard let list = surveyList(name),
              let first = rowsOf(list).first(where: { reads($0) == firstName }) ?? rowsOf(list).first else {
            lists[name] = ["error": "no \(name)"]
            continue
        }
        func now() -> [String: Any] {
            var state = focusedNow()
            let rows = (attribute(list, "AXSelectedRows") as? [AXUIElement])
                ?? (attribute(list, "AXSelectedChildren") as? [AXUIElement]) ?? []
            state["chosen"] = rows.map { reads($0) }
            if let focused = attribute(app, kAXFocusedUIElementAttribute) {
                state["focused reads"] = reads(focused as! AXUIElement)
            }
            return state
        }
        heard.removeAll()
        click(first)
        settle()
        var entry = now()
        entry["step"] = "click"
        entry["heard"] = heard
        var steps: [[String: Any]] = [entry]
        for press in presses {
            if press == "pause" {
                pump(1.5)
                continue
            }
            heard.removeAll()
            if press.hasPrefix("type ") {
                for letter in press.dropFirst(5) {
                    press_(String(letter))
                    pump(0.08)
                }
            } else {
                press_(press.replacingOccurrences(of: "ctrl+", with: "cmd+")
                    .replacingOccurrences(of: "delete", with: "fwddelete"))
            }
            settle()
            var entry = now()
            entry["step"] = press
            entry["heard"] = heard
            steps.append(entry)
        }
        lists[name] = ["steps": steps]
    }
    out["lists"] = lists
    var steps: [[String: Any]] = []
    if let first = rowsOf(list).first {
        heard.removeAll()
        click(first)
        settle()
        var entry = focusedNow().merging(chosen()) { a, _ in a }
        entry["step"] = "click"
        entry["heard"] = heard
        steps.append(entry)
    }
    for k in ["down", "down", "end", "home", "pagedown", "up", "space"] {
        steps.append(keyStep(k).merging(chosen()) { a, _ in a })
    }
    out["steps"] = steps
    return out
}
func press_(_ name: String) { press(name) }

/// Each control through the keys the other platforms' surveys press
/// (windows_uia_survey.py's CONTROL_KEYS, Alt as Option, Enter as Return;
/// macOS has no menu bar in the window): the focused element, what it is
/// now (open or closed, chosen, its value), the row a tree has chosen, and
/// what is told.
func controlSteps() -> [String: Any] {
    let walks: [(String, String, String, [String])] = [
        ("Survey tree", "click", "Fruits", ["right", "right", "down", "down", "right", "down", "left", "left", "end",
                                            "home", "left"]),
        ("Survey tab strip", "click", "Alpha", ["right", "right", "right", "left", "end", "home"]),
        ("Survey scale", "focus", "Survey scale", ["right", "up", "pageup", "pagedown", "end", "home", "left"]),
        ("Survey spin", "focus", "Survey spin", ["up", "up", "down", "pageup", "pagedown", "end", "home"]),
        ("Survey drop down", "focus", "Survey drop down", ["down", "up", "opt+down", "down", "return", "space",
                                                           "escape"]),
    ]
    func now() -> [String: Any] {
        var state = focusedNow()
        guard let focused = attribute(app, kAXFocusedUIElementAttribute) else { return state }
        let element = focused as! AXUIElement
        state["focused reads"] = reads(element)
        var shown: [String: Any] = [:]
        for key in ["AXValue", "AXDisclosing", "AXExpanded", "AXSelected", "AXDisclosureLevel"] {
            if let value = attribute(element, key) { shown[key] = describe(value) }
        }
        // A table or an outline keeps focus: the row it has chosen.
        if let rows = attribute(element, "AXSelectedRows") as? [AXUIElement] {
            shown["chosen"] = rows.map { row -> [String: Any] in
                var out: [String: Any] = ["reads": reads(row)]
                for key in ["AXDisclosing", "AXDisclosureLevel"] {
                    if let value = attribute(row, key) { out[key] = describe(value) }
                }
                return out
            }
        }
        state["state"] = shown
        return state
    }
    var out: [String: Any] = [:]
    for (name, how, start, presses) in walks {
        var target: AXUIElement? = byName[start]
        if how == "click", name == "Survey tree", let tree = surveyList(name) {
            target = rowsOf(tree).first(where: { reads($0) == start })
        }
        guard let element = target else {
            out[name] = ["error": "no \(start)"]
            continue
        }
        heard.removeAll()
        var result: Int32 = 0
        if how == "click" {
            click(element)
        } else {
            result = AXUIElementSetAttributeValue(element, kAXFocusedAttribute as CFString, kCFBooleanTrue).rawValue
        }
        settle()
        var entry = now()
        entry["step"] = "\(how) \(start)"
        entry["result"] = result
        entry["heard"] = heard
        var steps: [[String: Any]] = [entry]
        for press in presses {
            heard.removeAll()
            press_(press)
            settle()
            var entry = now()
            entry["step"] = press
            entry["heard"] = heard
            steps.append(entry)
        }
        // A menu or a drop-down left open closes before the next.
        press_("escape")
        settle()
        out[name] = ["steps": steps]
    }
    return out
}

var keysReport: [String: Any] = [:]
var tabsReport: [[String: Any]] = []
var listReport: [String: Any] = [:]
var controlsReport: [String: Any] = [:]
switch mode {
case "keys": keysReport = keySteps()
case "tabs": tabsReport = tabSteps()
case "list": listReport = listSteps()
case "controls": controlsReport = controlSteps()
default: surveySteps()
}

let report: [String: Any] = [
    "own input until": ownInputUntil, "mode": mode,
    "elements": mode == "survey" ? elements : [], "steps": steps, "registered": registered,
    "focused": describe(attribute(app, kAXFocusedUIElementAttribute)),
    "keys": keysReport, "tabs": tabsReport, "list": listReport, "controls": controlsReport,
]
let data = try! JSONSerialization.data(withJSONObject: report, options: [.sortedKeys, .prettyPrinted])
FileHandle.standardOutput.write(data)
