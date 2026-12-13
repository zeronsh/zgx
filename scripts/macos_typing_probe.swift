import AppKit
import CoreMedia
import IOKit
import ScreenCaptureKit
// macos_typing_probe: what typing looks like on screen, for any app whose
// window shows a focused text field or editor, its text light (#e6e6e6) on a
// dark ground and its caret drawn in the ground's colour: zgx's
// (scripts/typing_probe/field, editor) or AppKit's (scripts/typing_probe/
// TypingRef.swift). It types into that process alone, posting key events to
// its pid, captures its window with ScreenCaptureKit at 120 Hz in device
// pixels, and counts in each frame the window server shows how many glyphs
// the text has: each key types an `l`, a glyph narrow enough that no two
// touch, so a line's glyphs are its runs of lit pixel columns. Framework-
// neutral: it sees what was composited, not what the app reports.
//
//   macos_typing_probe PID TAPE OUT
//
// TAPE is `burst` (an `l` every 50 ms for 10 s, 20 keys a second, each held
// 40 ms) or `repeat` (an `l` held 5 s, repeating as the system's fastest key
// repeat does: 225 ms, then every 30 ms, each repeat flagged so), and
// `burst-lines` / `repeat-lines` the same with a Return every 40 keys (an
// editor's lines). OUT gets each frame's display time and glyph count. On
// stdout, one JSON line:
//   keys       `l` keys posted
//   shown      glyphs the last frame shows (fewer: keys lost)
//   lat_p50/p99/max   key down to the first frame showing its glyph, ms
//              (display time, not scan-out, which adds up to a refresh
//              alike for every app)
//   late       refreshes keys showed past the median key's, each key's
//              counted in whole refreshes: a frame that missed its refresh
//   merged     keys first shown in the same frame as the key before though
//              posted a refresh or more after it: an update the app skipped
//   cpu, ws_cpu   the app's and the window server's CPU while it typed, in %
//              of a core: CPU time from the first key to the capture's end
//              over the time from the first key to the last glyph shown.
//              The app's from its own counters (proc_pid_rusage); the window
//              server's, not this user's to read, from ps (setuid)
//   cpu_p      the share of the app's CPU on performance cores, %
//   minstr     the app's instructions per key, millions
//
// It needs Screen Recording and the right to post events, which it only
// checks: it never asks. On a machine someone uses, it refuses unless the
// input has been idle 20 minutes (ZGX_PROBE_IDLE_MINUTES), checked before
// and after: its window must stay in front, untouched. Its own keys count as
// input: they are the run's (`own_input_until`, its last key's time), and
// ZGX_PROBE_OWN_INPUT_UNTIL (host seconds) says input up to then was a run's
// before. Input after its last key fails the run.
//
//   swiftc -O scripts/macos_typing_probe.swift -o /tmp/zgx-typing-probe
//   target/release/zgx-run scripts/typing_probe/field &
//   sleep 3; /tmp/zgx-typing-probe $! burst /tmp/burst.txt
let nsapp = NSApplication.shared
nsapp.setActivationPolicy(.prohibited)

let args = Array(CommandLine.arguments.dropFirst())
guard args.count == 3, let pid = pid_t(args[0]) else {
    FileHandle.standardError.write("usage: macos_typing_probe PID TAPE OUT\n".data(using: .utf8)!)
    exit(2)
}
let tape = args[1], outPath = args[2]

func fail(_ why: String) -> Never {
    print("{\"error\":\"\(why)\"}")
    exit(3)
}
var tb = mach_timebase_info_data_t()
mach_timebase_info(&tb)
func secs(_ t: UInt64) -> Double { Double(t) * Double(tb.numer) / Double(tb.denom) / 1e9 }
func ticks(_ s: Double) -> UInt64 { UInt64(s * 1e9 * Double(tb.denom) / Double(tb.numer)) }
func now() -> Double { secs(mach_absolute_time()) }

// A process's CPU so far: (time on any core, on performance cores,
// instructions), times in seconds; nil if not this user's to read.
func usage(_ pid: pid_t) -> (Double, Double, Double)? {
    var info = rusage_info_v6()
    let read = withUnsafeMutablePointer(to: &info) { p in
        p.withMemoryRebound(to: rusage_info_t?.self, capacity: 1) { proc_pid_rusage(pid, RUSAGE_INFO_V6, $0) }
    }
    guard read == 0 else { return nil }
    // Mach time units (Apple silicon's 24 MHz), not nanoseconds.
    return (secs(info.ri_user_time + info.ri_system_time), secs(info.ri_user_ptime + info.ri_system_ptime), Double(info.ri_instructions))
}
func shell(_ args: [String]) -> String {
    let p = Process()
    p.executableURL = URL(fileURLWithPath: args[0])
    p.arguments = Array(args.dropFirst())
    let out = Pipe()
    p.standardOutput = out
    try? p.run()
    // Read to the end before waiting: a pipe holds 64 KB, and a command
    // writing more blocks until it is read.
    let data = out.fileHandleForReading.readDataToEndOfFile()
    p.waitUntilExit()
    return String(data: data, encoding: .utf8) ?? ""
}
// The window server's CPU time so far (`ps`: minutes:seconds), seconds.
let windowServer = pid_t(shell(["/usr/bin/pgrep", "-x", "WindowServer"]).split(separator: "\n").first ?? "")
func windowServerSeconds() -> Double {
    guard let pid = windowServer else { return 0 }
    let parts = shell(["/bin/ps", "-o", "time=", "-p", String(pid)]).trimmingCharacters(in: .whitespacesAndNewlines).split(separator: ":")
    return parts.reduce(0.0) { $0 * 60 + (Double($1) ?? 0) }
}

func idleSeconds() -> Double {
    let service = IOServiceGetMatchingService(kIOMainPortDefault, IOServiceMatching("IOHIDSystem"))
    defer { IOObjectRelease(service) }
    guard let value = IORegistryEntryCreateCFProperty(service, "HIDIdleTime" as CFString, kCFAllocatorDefault, 0)?.takeRetainedValue() as? NSNumber else { return 0 }
    return value.doubleValue / 1e9
}
let environment = ProcessInfo.processInfo.environment
let needIdle = Double(environment["ZGX_PROBE_IDLE_MINUTES"] ?? "20") ?? 20
let ownedBefore = environment["ZGX_PROBE_OWN_INPUT_UNTIL"].flatMap(Double.init) ?? 0
// Whether nobody has used the machine: idle long enough, or nothing since
// the last input of the probe's own (host seconds).
func untouched(ownUntil: Double) -> Bool {
    let idle = idleSeconds()
    return idle >= needIdle * 60 || now() - idle <= ownUntil + 0.5
}
guard untouched(ownUntil: ownedBefore) else { fail("someone is at the machine: input idle \(Int(idleSeconds() / 60)) min, under \(Int(needIdle))") }
guard CGPreflightScreenCaptureAccess() else { fail("no Screen Recording permission (it never asks)") }
guard CGPreflightPostEventAccess() else { fail("no permission to post events (it never asks)") }

// The keys, each (seconds from the start, key code, characters, down,
// autorepeat). `l` is ANSI L (37), Return 36, Space 49; the characters go
// with each event, so the keyboard layout doesn't matter. A tape is `burst`
// or `repeat`, then any of `-lines` (a Return before every 40th `l`),
// `-words` (a space before every 6th, as prose has) and `-long` (a burst of
// 1,200, a repeat held 30 s). Only the `l`s are timed.
struct Key { let at: Double; let code: CGKeyCode; let chars: String; let down: Bool; let repeats: Bool }
var keys: [Key] = []
let parts = tape.split(separator: "-").map(String.init)
let lines = parts.contains("lines"), words = parts.contains("words"), long = parts.contains("long")
// `-mid`: typed into text already there (a scene prefilled, its caret in
// it): no glyph count can time the keys of a paragraph reflowing, so only
// CPU and instructions are measured.
let mid = parts.contains("mid")
guard ["burst", "repeat"].contains(parts[0]),
      Set(parts.dropFirst()).isSubset(of: ["lines", "words", "long", "mid"]) else {
    fail("unknown tape \(tape): burst or repeat, then -lines, -words, -long or -mid")
}
// A Return or space before the `i`th `l`, `lead` seconds ahead of it.
func breakBefore(_ i: Int, _ at: Double, lead: Double) {
    if lines && i > 0 && i % 40 == 0 {
        keys.append(Key(at: at - lead, code: 36, chars: "\r", down: true, repeats: false))
        keys.append(Key(at: at - lead / 2, code: 36, chars: "\r", down: false, repeats: false))
    } else if words && i > 0 && i % 6 == 0 {
        keys.append(Key(at: at - lead, code: 49, chars: " ", down: true, repeats: false))
        keys.append(Key(at: at - lead / 2, code: 49, chars: " ", down: false, repeats: false))
    }
}
// A burst's keys come 50 ms apart and up to a 120 Hz refresh more, the
// same for every run: 50 ms alone is 6 refreshes, every key at one phase of
// the refresh, and a run's latency that phase's.
var seed: UInt64 = 0x9E37_79B9_7F4A_7C15
func jitter() -> Double {
    seed = seed &* 6_364_136_223_846_793_005 &+ 1_442_695_040_888_963_407
    return Double(seed >> 11) / Double(1 << 53) / 120
}
if parts[0] == "burst" {
    var at = 0.0
    for i in 0..<(long ? 1200 : 200) {
        if i > 0 { at += 0.05 + jitter() }
        breakBefore(i, at, lead: 0.025)
        keys.append(Key(at: at, code: 37, chars: "l", down: true, repeats: false))
        keys.append(Key(at: at + 0.04, code: 37, chars: "l", down: false, repeats: false))
    }
} else {
    // Held: the first at 0, repeats from 225 ms every 30 ms (System
    // Settings' fastest).
    var at = 0.0, i = 0
    while at < (long ? 30 : 5) {
        breakBefore(i, at, lead: 0.012)
        keys.append(Key(at: at, code: 37, chars: "l", down: true, repeats: i > 0))
        at = i == 0 ? 0.225 : at + 0.03
        i += 1
    }
    keys.append(Key(at: at, code: 37, chars: "l", down: false, repeats: false))
}
keys.sort { $0.at < $1.at }

final class Recorder: NSObject, SCStreamOutput {
    var frames: [(Double, Int)] = []
    let lock = NSLock()
    var scale = 2.0
    func stream(_ stream: SCStream, didOutputSampleBuffer buffer: CMSampleBuffer, of type: SCStreamOutputType) {
        guard type == .screen,
              let att = CMSampleBufferGetSampleAttachmentsArray(buffer, createIfNecessary: false) as? [[SCStreamFrameInfo: Any]],
              let raw = att.first?[.status] as? Int, SCFrameStatus(rawValue: raw) == .complete,
              let display = att.first?[.displayTime] as? UInt64,
              let px = CMSampleBufferGetImageBuffer(buffer) else { return }
        CVPixelBufferLockBaseAddress(px, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(px, .readOnly) }
        guard let base = CVPixelBufferGetBaseAddress(px) else { return }
        let (w, h, rowBytes) = (CVPixelBufferGetWidth(px), CVPixelBufferGetHeight(px), CVPixelBufferGetBytesPerRow(px))
        // Lit: the text's colour, not its ground, a focus ring or the title.
        func lit(_ x: Int, _ y: Int) -> Bool {
            let p = base.advanced(by: y * rowBytes + x * 4).assumingMemoryBound(to: UInt8.self)
            return Int(p[0]) + Int(p[1]) + Int(p[2]) > 3 * 160
        }
        // Below the title bar (its title is lit) and inside the edges.
        let (top, inset) = (Int(44 * scale), Int(8 * scale))
        var glyphs = 0
        var y = top
        while y < h - inset {
            // A line's band: rows with something lit, from the first to the
            // first unlit row after it.
            var any = false
            for x in inset..<(w - inset) where lit(x, y) { any = true; break }
            if !any { y += 1; continue }
            var bottom = y
            var columns = [Bool](repeating: false, count: w)
            while bottom < h - inset {
                var row = false
                for x in inset..<(w - inset) where lit(x, bottom) { columns[x] = true; row = true }
                if !row { break }
                bottom += 1
            }
            var inRun = false
            for x in inset..<(w - inset) {
                if columns[x] && !inRun { glyphs += 1 }
                inRun = columns[x]
            }
            y = bottom + 1
        }
        lock.lock()
        frames.append((secs(display), glyphs))
        lock.unlock()
    }
}

let recorder = Recorder()
let ready = DispatchSemaphore(value: 0)
var running: SCStream?
var windowNumber = 0
SCShareableContent.getExcludingDesktopWindows(true, onScreenWindowsOnly: true) { content, error in
    guard let content else { fail("no shareable content: \(String(describing: error))") }
    let windows = content.windows.filter { $0.owningApplication?.processID == pid }
    guard let win = windows.max(by: { $0.frame.width * $0.frame.height < $1.frame.width * $1.frame.height }) else { fail("no on-screen window of \(pid)") }
    windowNumber = Int(win.windowID)
    let scale = NSScreen.screens.first { $0.frame.intersects(win.frame) }?.backingScaleFactor ?? 2
    recorder.scale = Double(scale)
    let config = SCStreamConfiguration()
    config.width = Int(win.frame.width * scale)
    config.height = Int(win.frame.height * scale)
    config.minimumFrameInterval = CMTime(value: 1, timescale: 120)
    config.pixelFormat = kCVPixelFormatType_32BGRA
    config.showsCursor = false
    config.queueDepth = 8
    let stream = SCStream(filter: SCContentFilter(desktopIndependentWindow: win), configuration: config, delegate: nil)
    try! stream.addStreamOutput(recorder, type: .screen, sampleHandlerQueue: DispatchQueue(label: "capture", qos: .userInteractive))
    stream.startCapture { error in
        if let error { fail("capture failed: \(error)") }
        running = stream
        ready.signal()
    }
}
ready.wait()
Thread.sleep(forTimeInterval: 1)
recorder.lock.lock()
let before = recorder.frames.last?.1 ?? 0
recorder.lock.unlock()
guard mid || before == 0 else { fail("the text isn't empty before typing: \(before) glyphs") }

// Posted to the app's process alone, never to the system's input, from a
// thread of its own at each key's time; each says its window (field 51, the
// event's window number), as a key the window server routes does.
let source = CGEventSource(stateID: .privateState)
guard let appBefore = usage(pid) else { fail("can't read \(pid)'s CPU (proc_pid_rusage)") }
let wsBefore = windowServerSeconds()
let start = now() + 0.2
var posted: [Double] = []
let typed = DispatchSemaphore(value: 0)
Thread.detachNewThread {
    Thread.current.qualityOfService = .userInteractive
    let origin = mach_absolute_time() + ticks(0.2)
    var times: [Double] = []
    for key in keys {
        mach_wait_until(origin + ticks(key.at))
        guard let event = CGEvent(keyboardEventSource: source, virtualKey: key.code, keyDown: key.down) else { continue }
        let units = Array(key.chars.utf16)
        event.keyboardSetUnicodeString(stringLength: units.count, unicodeString: units)
        event.setIntegerValueField(.keyboardEventAutorepeat, value: key.repeats ? 1 : 0)
        event.setIntegerValueField(CGEventField(rawValue: 51)!, value: Int64(windowNumber))
        event.timestamp = clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
        let at = now()
        event.postToPid(pid)
        if key.down && key.code == 37 { times.append(at) }
    }
    posted = times
    typed.signal()
}
typed.wait()
let lastKey = now()
// Until every glyph shows (a lost key never comes), at most 2 s.
while now() < lastKey + 2 {
    if mid { Thread.sleep(forTimeInterval: 0.7); break }
    Thread.sleep(forTimeInterval: 0.1)
    recorder.lock.lock()
    let count = recorder.frames.last?.1 ?? 0
    recorder.lock.unlock()
    if count >= posted.count { break }
}
Thread.sleep(forTimeInterval: 0.3)
running?.stopCapture { _ in ready.signal() }
ready.wait()
let appAfter = usage(pid) ?? appBefore
let wsAfter = windowServerSeconds()
let ownUntil = max(ownedBefore, lastKey)
let touched = !untouched(ownUntil: ownUntil)

recorder.lock.lock()
let frames = recorder.frames.filter { $0.0 >= start - 0.5 }
recorder.lock.unlock()
var text = "# start \(start) keys \(posted.map { String(format: "%.6f", $0) }.joined(separator: " "))\n"
for (t, n) in frames { text += String(format: "%.6f %d\n", t, n) }
try? text.write(toFile: outPath, atomically: true, encoding: .utf8)

let refresh = 1.0 / 120
// Each key's first frame showing its glyph: the first with as many.
var latency: [Double] = []
var firstFrame: [Double?] = []
var at = 0
for (k, t) in posted.enumerated() where !mid {
    while at < frames.count && (frames[at].1 < k + 1 || frames[at].0 < t) { at += 1 }
    if at < frames.count {
        latency.append((frames[at].0 - t) * 1e3)
        firstFrame.append(frames[at].0)
    } else {
        firstFrame.append(nil)
    }
}
func pct(_ v: [Double], _ q: Double) -> Double {
    let s = v.sorted()
    return s.isEmpty ? -1 : s[min(s.count - 1, Int(q * Double(s.count)))]
}
let median = pct(latency, 0.5)
let late = latency.map { max(0, Int((($0 - median) / (refresh * 1e3)).rounded(.down))) }.reduce(0, +)
var merged = 0
for k in 1..<max(1, posted.count) where k < firstFrame.count {
    if let a = firstFrame[k - 1], let b = firstFrame[k], a == b, posted[k] - posted[k - 1] >= refresh { merged += 1 }
}
let shown = frames.last?.1 ?? 0
let lastShown = firstFrame.compactMap { $0 }.max() ?? lastKey
// CPU over the typing, to the last key or the last glyph shown, whichever
// is later (a field that scrolls stops showing them all).
let typing = max(1e-3, max(lastShown, lastKey) - (posted.first ?? start))
let appTime = appAfter.0 - appBefore.0
let summary: [String: Any] = [
    "keys": posted.count, "shown": shown,
    "lat_p50": median, "lat_p99": pct(latency, 0.99), "lat_max": latency.max() ?? -1,
    "late": late, "merged": merged,
    "cpu": appTime / typing * 100, "ws_cpu": (wsAfter - wsBefore) / typing * 100,
    "cpu_p": appTime > 0 ? (appAfter.1 - appBefore.1) / appTime * 100 : 0,
    "minstr": (appAfter.2 - appBefore.2) / Double(max(1, posted.count)) / 1e6,
    "own_input_until": ownUntil,
]
let json = try! JSONSerialization.data(withJSONObject: summary, options: [.sortedKeys])
print(String(data: json, encoding: .utf8)!)
if touched { FileHandle.standardError.write("someone used the machine during the run: discard it\n".data(using: .utf8)!); exit(4) }
