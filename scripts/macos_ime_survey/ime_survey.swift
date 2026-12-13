// What a real input method does in a running app's entry and text view, as
// JSON, for comparing zgx's with AppKit's (`macos_ime_survey.py`): it turns
// on the input method (the Japanese IME's romaji typing, or Pinyin), puts
// the caret in each field and types real keys, and after each records the
// field's value and selection, the boxes of the composition's start and of
// the selection (`AXBoundsForRange`), the input method's windows on screen
// (its candidates), and each place the input method asked the app for
// (`firstRectForCharacterRange:`, from the app's stderr, `log`).
//
//     swiftc -O scripts/macos_ime_survey/ime_survey.swift -o /tmp/ime_survey
//     /tmp/ime_survey <pid> <japanese|chinese> <log>
//
// Exits 3 when this process may not use other apps' accessibility, 4 when
// the input method can't be turned on.
import AppKit
import ApplicationServices
import Carbon

let arguments = CommandLine.arguments
guard arguments.count == 4, let pid = pid_t(arguments[1]), ["japanese", "chinese"].contains(arguments[2]) else {
    FileHandle.standardError.write("usage: ime_survey <pid> <japanese|chinese> <log>\n".data(using: .utf8)!)
    exit(2)
}
let ime = arguments[2]
let logPath = arguments[3]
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
func selection(_ element: AXUIElement) -> [Int]? {
    guard let value = attribute(element, "AXSelectedTextRange"), CFGetTypeID(value) == AXValueGetTypeID() else {
        return nil
    }
    var r = CFRange()
    AXValueGetValue(value as! AXValue, .cfRange, &r)
    return [r.location, r.length]
}
/// A range's box, top-left screen points: [x, y, width, height].
func bounds(_ element: AXUIElement, _ location: Int, _ length: Int) -> [Double]? {
    guard let value = parameterized(element, "AXBoundsForRange", range(location, length)),
          CFGetTypeID(value) == AXValueGetTypeID() else { return nil }
    var r = CGRect.zero
    AXValueGetValue(value as! AXValue, .cgRect, &r)
    return [r.origin.x, r.origin.y, r.size.width, r.size.height].map { (Double($0) * 10).rounded() / 10 }
}

// The fields, by the names both apps give them.
var byName: [String: AXUIElement] = [:]
func walk(_ element: AXUIElement, _ depth: Int) {
    guard depth < 12 else { return }
    for key in [kAXTitleAttribute, kAXDescriptionAttribute] {
        if let name = attribute(element, key) as? String, !name.isEmpty, byName[name] == nil {
            byName[name] = element
        }
    }
    for child in attribute(element, kAXChildrenAttribute) as? [AXUIElement] ?? [] {
        walk(child, depth + 1)
    }
}
let fields = ["Survey entry", "Survey text view"]
for _ in 0..<50 where fields.contains(where: { byName[$0] == nil }) {
    for window in attribute(app, kAXWindowsAttribute) as? [AXUIElement] ?? [] {
        walk(window, 0)
    }
    if fields.contains(where: { byName[$0] == nil }) { Thread.sleep(forTimeInterval: 0.2) }
}

// The input method, by its input source.
func sourceID(_ source: TISInputSource) -> String {
    guard let id = TISGetInputSourceProperty(source, kTISPropertyInputSourceID) else { return "?" }
    return Unmanaged<CFString>.fromOpaque(id).takeUnretainedValue() as String
}
func source(_ id: String) -> TISInputSource? {
    let filter = [kTISPropertyInputSourceID as String: id] as CFDictionary
    return (TISCreateInputSourceList(filter, true)?.takeRetainedValue() as? [TISInputSource])?.first
}
func current() -> String { sourceID(TISCopyCurrentKeyboardInputSource().takeRetainedValue()) }
let (parent, mode) = ime == "japanese"
    ? ("com.apple.inputmethod.Kotoeri.RomajiTyping", "com.apple.inputmethod.Kotoeri.RomajiTyping.Japanese")
    : ("com.apple.inputmethod.SCIM", "com.apple.inputmethod.SCIM.ITABC")
var enabled: [String: Int32] = [:]
for id in [parent, mode] {
    if let s = source(id) { enabled[id] = TISEnableInputSource(s) }
}
let before = current()
func turnOn() -> Int32 {
    guard let s = source(mode) else { return -1 }
    return TISSelectInputSource(s)
}

// Keys as a keyboard's reach the system (the HID tap): the input method
// sees them as it sees a user's. The app is brought to the front first.
let codes: [String: CGKeyCode] = [
    "a": 0, "s": 1, "d": 2, "f": 3, "h": 4, "g": 5, "z": 6, "x": 7, "c": 8, "v": 9, "b": 11, "q": 12,
    "w": 13, "e": 14, "r": 15, "y": 16, "t": 17, "1": 18, "o": 31, "u": 32, "i": 34, "p": 35, "l": 37,
    "j": 38, "k": 40, "n": 45, "m": 46, "space": 49, "return": 36, "escape": 53, "left": 123,
    "right": 124, "down": 125, "up": 126, "delete": 51,
]
func press(_ name: String) {
    guard let code = codes[name] else { return }
    let arrow: CGEventFlags = (123...126).contains(code) ? [.maskNumericPad, .maskSecondaryFn] : []
    for down in [true, false] {
        guard let event = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down) else { continue }
        // The key alone, its character the layout's: an input method
        // takes a key with a character set as typed text, not to compose.
        event.flags = arrow
        event.post(tap: .cghidEventTap)
        usleep(30_000)
    }
}

// What the app's stderr says since last read: each place asked for, and
// what the input method sent (`IMECALL` lines, in `calls`).
var logOffset: UInt64 = 0
var calls: [String] = []
// The questions it asked (`CLIENT` lines): which, how many each key.
var clientCalls: [String] = []
let screenHeight = Double(CGDisplayBounds(CGMainDisplayID()).height)
func asked() -> [[String: Any]] {
    guard let handle = FileHandle(forReadingAtPath: logPath) else { return [] }
    defer { try? handle.close() }
    try? handle.seek(toOffset: logOffset)
    let data = handle.readDataToEndOfFile()
    logOffset += UInt64(data.count)
    var out: [[String: Any]] = []
    let lines = String(decoding: data, as: UTF8.self).split(separator: "\n")
    calls += lines.filter { $0.hasPrefix("IMECALL ") }.map { String($0.dropFirst(8)) }
    clientCalls += lines.filter { $0.hasPrefix("CLIENT ") }.map { String($0.dropFirst(7)) }
    for line in lines where line.hasPrefix("FIRSTRECT") {
        let p = line.split(separator: " ").map(String.init)
        guard p.count >= 12, let x = Double(p[8]), let y = Double(p[9]), let w = Double(p[10]),
              let h = Double(p[11]) else { continue }
        // Cocoa's screen points (origin bottom left) to the top-left ones AX uses.
        out.append(["asked": [Int(p[2]) ?? -1, Int(p[3]) ?? -1], "actual": [Int(p[5]) ?? -1, Int(p[6]) ?? -1],
                    "rect": [x, screenHeight - y - h, w, h].map { ($0 * 10).rounded() / 10 }])
    }
    return out
}

// Windows on screen that aren't the app's and weren't there before:
// the input method's.
func screenWindows() -> [[String: Any]] {
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID)
        as? [[String: Any]] ?? []
    return list.filter { ($0[kCGWindowOwnerPID as String] as? Int32) != pid }
}
var baseline = Set<Int>()
func imeWindows() -> [[String: Any]] {
    screenWindows().compactMap { w in
        let owner = w[kCGWindowOwnerName as String] as? String ?? ""
        let inputMethod = ["Japanese", "SCIM", "Kotoeri", "TextInput", "Input"].contains { owner.contains($0) }
        guard let number = w[kCGWindowNumber as String] as? Int, inputMethod || !baseline.contains(number),
              let b = w[kCGWindowBounds as String] as? [String: Double] else { return nil }
        return ["owner": w[kCGWindowOwnerName as String] as? String ?? "?",
                "layer": w[kCGWindowLayer as String] as? Int ?? 0,
                "rect": [b["X"] ?? 0, b["Y"] ?? 0, b["Width"] ?? 0, b["Height"] ?? 0]]
    }
}

var report: [String: Any] = ["ime": ime, "pid": pid, "enabled": enabled, "source before": before,
                             "screen height": screenHeight]
var fieldReports: [[String: Any]] = []
let steps: [(String, [String])] = ime == "japanese"
    ? [("type n", ["n"]), ("type i", ["i"]), ("type h", ["h"]), ("type o", ["o"]), ("type n", ["n"]),
       ("type g", ["g"]), ("type o", ["o"]), ("left in the composition", ["left"]),
       ("right in the composition", ["right"]), ("space converts", ["space"]),
       ("space lists candidates", ["space"]), ("down a candidate", ["down"]),
       ("return commits", ["return"]), ("type k", ["k"]), ("type a", ["a"]), ("type n", ["n"]),
       ("type a", ["a"]), ("escape", ["escape"]), ("escape again", ["escape"])]
    : [("type n", ["n"]), ("type i", ["i"]), ("type h", ["h"]), ("type a", ["a"]), ("type o", ["o"]),
       ("left in the composition", ["left"]), ("right in the composition", ["right"]),
       ("1 takes the first candidate", ["1"]), ("type n", ["n"]), ("type i", ["i"]), ("type h", ["h"]),
       ("type a", ["a"]), ("type o", ["o"]), ("escape", ["escape"]), ("escape again", ["escape"])]

// An input method answers a process's first keys only once it has
// connected to it, seconds after its source is chosen: until then keys
// type as the layout's. A key composes once the method sends marked text
// for it; the warm up types one until it does, takes it back (Escape, or
// Delete for a key typed as is), and says how many tries it took. Pinyin
// may type every key as is in an input context active when it was chosen:
// from the sixth try the app is left for Finder and back (its contexts
// deactivate and activate again), from the twelfth the layout is chosen
// and the input method again; `tricks` says which were tried.
func warmUp(_ element: AXUIElement, _ caret: Int) -> [String: Any] {
    let original = attribute(element, kAXValueAttribute) as? String
    let deadline = Date().addingTimeInterval(45)
    var tries = 0
    var composed = false
    var tricks: [String] = []
    while !composed && Date() < deadline {
        tries += 1
        if tries == 6 || tries == 9 {
            tricks.append("app switch at \(tries)")
            NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.finder").first?
                .activate(options: [])
            Thread.sleep(forTimeInterval: 0.8)
            NSRunningApplication(processIdentifier: pid)?.activate(options: [])
            Thread.sleep(forTimeInterval: 0.8)
            AXUIElementSetAttributeValue(element, kAXFocusedAttribute as CFString, kCFBooleanTrue)
            AXUIElementSetAttributeValue(element, "AXSelectedTextRange" as CFString, range(caret, 0))
            Thread.sleep(forTimeInterval: 0.3)
        }
        if tries == 12 || tries == 15 {
            tricks.append("source again at \(tries)")
            if let s = source(before) { TISSelectInputSource(s) }
            Thread.sleep(forTimeInterval: 0.8)
            _ = turnOn()
            Thread.sleep(forTimeInterval: 0.8)
        }
        _ = asked()
        calls = []
        press("n")
        Thread.sleep(forTimeInterval: 1.0)
        _ = asked()
        composed = calls.contains { $0.hasPrefix("marked \"") && !$0.hasPrefix("marked \"\"") }
        if composed {
            press("escape")
            Thread.sleep(forTimeInterval: 0.3)
            press("escape")
        } else {
            press("delete")
        }
        Thread.sleep(forTimeInterval: 0.6)
        if let original, attribute(element, kAXValueAttribute) as? String != original {
            AXUIElementSetAttributeValue(element, kAXValueAttribute as CFString, original as CFString)
        }
        AXUIElementSetAttributeValue(element, "AXSelectedTextRange" as CFString, range(caret, 0))
        Thread.sleep(forTimeInterval: 0.3)
    }
    let restored = attribute(element, kAXValueAttribute) as? String
    return ["tries": tries, "composed": composed, "restored": restored == original, "calls": calls,
            "tricks": tricks, "source": current()]
}

AXUIElementSetAttributeValue(app, kAXFrontmostAttribute as CFString, kCFBooleanTrue)
Thread.sleep(forTimeInterval: 0.5)
for (field, caret) in [("Survey entry", 6), ("Survey text view", 27)] {
    guard let element = byName[field] else {
        fieldReports.append(["field": field, "error": "no element named \(field)"])
        continue
    }
    var out: [String: Any] = ["field": field]
    AXUIElementSetAttributeValue(element, kAXFocusedAttribute as CFString, kCFBooleanTrue)
    Thread.sleep(forTimeInterval: 0.3)
    AXUIElementSetAttributeValue(element, "AXSelectedTextRange" as CFString, range(caret, 0))
    Thread.sleep(forTimeInterval: 0.3)
    out["value before"] = attribute(element, kAXValueAttribute) as? String
    out["selected"] = turnOn()
    Thread.sleep(forTimeInterval: 0.8)
    out["source"] = current()
    baseline = Set(screenWindows().compactMap { $0[kCGWindowNumber as String] as? Int })
    out["warm up"] = warmUp(element, caret)
    _ = asked()
    calls = []
    clientCalls = []
    let start = selection(element)?[0] ?? caret
    out["composition start"] = start
    out["start box"] = bounds(element, start, 0)
    out["start character box"] = bounds(element, start, 1)
    out["field frame"] = {
        guard let p = attribute(element, kAXPositionAttribute), let s = attribute(element, kAXSizeAttribute)
        else { return nil }
        var point = CGPoint.zero, size = CGSize.zero
        AXValueGetValue(p as! AXValue, .cgPoint, &point)
        AXValueGetValue(s as! AXValue, .cgSize, &size)
        return [point.x, point.y, size.width, size.height].map { Double($0) }
    }() as [Double]?
    var records: [[String: Any]] = []
    for (name, keys) in steps {
        keys.forEach(press)
        Thread.sleep(forTimeInterval: 0.9)
        var record: [String: Any] = ["step": name]
        let value = attribute(element, kAXValueAttribute) as? String ?? ""
        record["value"] = value
        let sel = selection(element)
        record["selection"] = sel
        if let sel { record["selection box"] = bounds(element, sel[0], sel[1]) }
        record["ime windows"] = imeWindows()
        record["asked"] = asked()
        record["calls"] = calls
        calls = []
        record["client"] = clientCalls
        clientCalls = []
        records.append(record)
    }
    out["steps"] = records
    fieldReports.append(out)
}
report["fields"] = fieldReports
// Back to the layout there was, the input method left enabled.
if let s = source(before) { TISSelectInputSource(s) }
let data = try! JSONSerialization.data(withJSONObject: report, options: [.prettyPrinted, .sortedKeys])
FileHandle.standardOutput.write(data)
