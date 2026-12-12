import AppKit
import CoreMedia
import IOKit
import ScreenCaptureKit
// macos_scroll_probe: what a scroll looks like on screen, for any app whose
// rows show their index as 12 cells of 8 points (black 0, white 1, most
// significant first) at the left of rows 40 points tall: zgx's stripes scene
// (scripts/scroll_probe/stripes) or AppKit's (scripts/scroll_probe/
// StripesRef.swift). It captures the app's window with ScreenCaptureKit at
// 120 Hz in device pixels, runs a command that starts a wheel tape there,
// and reads, in each frame the window server shows, where the list stands at
// a quarter, half and three quarters of its height. Framework-neutral: it
// sees what was composited, not what the app reports.
//
//   macos_scroll_probe PID SECONDS TAPE OUT [--start-log FILE] [--own-input] -- COMMAND...
//
// TAPE is the tape the command plays (a zgx wheel tape, `ms pixel dx dy
// phase`), for when each event fell due. The tape's start is read, on the
// host clock, from the command's output or FILE (`from host time S s`):
// `zgx inspect replay` says it, as does StripesRef. TAPE `-` is no input: the
// command starts an animation, and there is no latency to measure. OUT gets
// each frame's display time and offsets. On stdout, one JSON line:
//   frames     frames showing a new position
//   torn       frames whose three heights disagree (a tear: rows from two frames)
//   backward   frames showing a position before the last (a stale frame)
//   missed     refreshes without a new frame inside a gesture (gaps over
//              1.5 refreshes, counted in refreshes; not across a step of a
//              point or less, a slow coast's own pace)
//   p2p_p50/p99/max   present-to-present, ms
//   lat_p50/p99       input to present: a frame's display time after the
//              event that asked for its position (ms; display time, not
//              scan-out, which adds up to a refresh alike for every app)
//   cpu, ws_cpu   the app's and the window server's CPU while the rows
//              moved, in % of a core: CPU time from the command's start to
//              the capture's end over the time from the first new position
//              to the last. The app's from its own counters
//              (proc_pid_rusage); the window server's, not this user's to
//              read, from ps (setuid) at the same moments
//   cpu_p      the share of the app's CPU on performance cores, %
//   minstr     the app's instructions per new position, millions
//   judder_p50/p99    how far each new position stands from a steady
//              motion's (a line through them all, the first and last half
//              second left out), in ms of that motion: a frame drawn for
//              the wrong time, or shown a refresh late, sits off the line
//
// It needs Screen Recording, which it only checks (CGPreflightScreenCaptureAccess):
// it never asks. On a machine someone uses, it refuses unless the input has
// been idle 20 minutes (ZGX_PROBE_IDLE_MINUTES), checked before and after:
// its window must stay in front, untouched. Events posted to a process count
// as input too (AppKit's reference posts its tape so): with --own-input the
// command's tape is input of the probe's own, its end printed as
// `own_input_until`, and ZGX_PROBE_OWN_INPUT_UNTIL (host seconds) says that
// input up to then was a run's before. Either way no input may come after
// it; input during such a tape goes unseen.
//
//   swiftc -O scripts/macos_scroll_probe.swift -o /tmp/zgx-scroll-probe
//   ZGX_INSPECT_SOCKET=1 target/release/zgx-run scripts/scroll_probe/stripes &
//   /tmp/zgx-scroll-probe $! 12 scripts/scroll_probe/steady.tape /tmp/steady.txt -- \
//     target/release/zgx inspect --app $! replay '#stripes' scripts/scroll_probe/steady.tape
let nsapp = NSApplication.shared
nsapp.setActivationPolicy(.prohibited)

var args = Array(CommandLine.arguments.dropFirst())
guard let dash = args.firstIndex(of: "--"), dash >= 4 else {
    FileHandle.standardError.write("usage: macos_scroll_probe PID SECONDS TAPE OUT [--start-log FILE] [--own-input] -- COMMAND...\n".data(using: .utf8)!)
    exit(2)
}
let command = Array(args[(dash + 1)...])
args = Array(args[..<dash])
let pid = pid_t(args[0])!, seconds = Double(args[1])!, tapePath = args[2], outPath = args[3]
let startLog = args.firstIndex(of: "--start-log").map { args[$0 + 1] }
let ownInput = args.contains("--own-input")

// A process's CPU so far: (time on any core, on performance cores,
// instructions), times in seconds; nil if not this user's to read.
func usage(_ pid: pid_t) -> (Double, Double, Double)? {
    var info = rusage_info_v6()
    let read = withUnsafeMutablePointer(to: &info) { p in
        p.withMemoryRebound(to: rusage_info_t?.self, capacity: 1) { proc_pid_rusage(pid, RUSAGE_INFO_V6, $0) }
    }
    guard read == 0 else { return nil }
    // Mach time units (Apple silicon's 24 MHz), not nanoseconds.
    var tb = mach_timebase_info_data_t()
    mach_timebase_info(&tb)
    let s = { (t: UInt64) in Double(t) * Double(tb.numer) / Double(tb.denom) / 1e9 }
    return (s(info.ri_user_time + info.ri_system_time), s(info.ri_user_ptime + info.ri_system_ptime), Double(info.ri_instructions))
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

func fail(_ why: String) -> Never {
    print("{\"error\":\"\(why)\"}")
    exit(3)
}
var tb = mach_timebase_info_data_t()
mach_timebase_info(&tb)
func secs(_ t: UInt64) -> Double { Double(t) * Double(tb.numer) / Double(tb.denom) / 1e9 }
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
    return idle >= needIdle * 60 || secs(mach_absolute_time()) - idle <= ownUntil + 0.5
}
guard untouched(ownUntil: ownedBefore) else { fail("someone is at the machine: input idle \(Int(idleSeconds() / 60)) min, under \(Int(needIdle))") }
guard CGPreflightScreenCaptureAccess() else { fail("no Screen Recording permission (it never asks)") }

final class Recorder: NSObject, SCStreamOutput {
    var frames: [(Double, [Double])] = []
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
        let (w, h, stride) = (CVPixelBufferGetWidth(px), CVPixelBufferGetHeight(px), CVPixelBufferGetBytesPerRow(px))
        func lum(_ x: Int, _ y: Int) -> Int {
            let p = base.advanced(by: y * stride + x * 4).assumingMemoryBound(to: UInt8.self)
            return (Int(p[0]) + Int(p[1]) + Int(p[2])) / 3
        }
        // The code at pixel row y: nil unless every cell is clearly black or white.
        func code(_ y: Int) -> Int? {
            var v = 0
            for b in 0..<12 {
                let x = Int((Double(b) * 8 + 4) * scale)
                guard x < w else { return nil }
                let l = lum(x, y)
                if l > 200 { v = v * 2 + 1 } else if l < 50 { v = v * 2 } else { return nil }
            }
            return v
        }
        var offsets: [Double] = []
        for band in [0.25, 0.5, 0.75] {
            var y = Int(Double(h) * band)
            // Down to where the code becomes the next row's: the offset, in
            // points (plus the window's constant inset).
            guard let start = code(y) else { continue }
            let limit = min(h - 1, y + Int(100 * scale))
            while y < limit {
                y += 1
                if let c = code(y), c != start {
                    if c == start + 1 { offsets.append((Double(c) * 40 * scale - Double(y)) / scale) }
                    break
                }
            }
        }
        lock.lock()
        frames.append((secs(display), offsets))
        lock.unlock()
    }
}

let recorder = Recorder()
let ready = DispatchSemaphore(value: 0)
var running: SCStream?
SCShareableContent.getExcludingDesktopWindows(true, onScreenWindowsOnly: true) { content, error in
    guard let content else { fail("no shareable content: \(String(describing: error))") }
    let windows = content.windows.filter { $0.owningApplication?.processID == pid }
    guard let win = windows.max(by: { $0.frame.width * $0.frame.height < $1.frame.width * $1.frame.height }) else { fail("no on-screen window of \(pid)") }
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
guard let appBefore = usage(pid) else { fail("can't read \(pid)'s CPU (proc_pid_rusage)") }
let wsBefore = windowServerSeconds()
let process = Process()
process.executableURL = URL(fileURLWithPath: command[0])
process.arguments = Array(command.dropFirst())
let pipe = Pipe()
process.standardOutput = pipe
process.standardError = pipe
try! process.run()
let launched = secs(mach_absolute_time())
Thread.sleep(forTimeInterval: seconds)
running?.stopCapture { _ in ready.signal() }
ready.wait()
let appAfter = usage(pid) ?? appBefore
let wsAfter = windowServerSeconds()
process.waitUntilExit()
let said = String(data: pipe.fileHandleForReading.readDataToEndOfFile(), encoding: .utf8) ?? ""

// When the tape started, on the host clock.
func hostStart(_ text: String) -> Double? {
    guard let r = text.range(of: "from host time ") else { return nil }
    return Double(text[r.upperBound...].prefix { "0123456789.".contains($0) })
}
let logText = startLog.flatMap { try? String(contentsOfFile: $0, encoding: .utf8) } ?? ""
let noTape = tapePath == "-"
guard let start = hostStart(said) ?? hostStart(logText) ?? (noTape ? launched : nil) else { fail("the command did not say when its tape started: \(said.prefix(200))") }
// Each event's time and the motion done once it is.
var due: [(Double, Double)] = []
var done = 0.0
var tapeEnd = start
for line in ((noTape ? nil : try? String(contentsOfFile: tapePath, encoding: .utf8)) ?? "").split(separator: "\n") where !line.hasPrefix("#") {
    let p = line.split(separator: " ")
    guard p.count >= 5, p[1] == "pixel", let at = Double(p[0]), let dy = Double(p[3]) else { continue }
    done += abs(dy)
    tapeEnd = max(tapeEnd, start + at / 1e3)
    if dy != 0 { due.append((start + at / 1e3, done)) }
}
let ownUntil = ownInput ? max(ownedBefore, tapeEnd) : ownedBefore
let touched = !untouched(ownUntil: ownUntil)

recorder.lock.lock()
let frames = recorder.frames
recorder.lock.unlock()
var text = "# start \(start)\n"
for (t, o) in frames { text += String(format: "%.6f", t) + " " + o.map { String(format: "%.2f", $0) }.joined(separator: " ") + "\n" }
try? text.write(toFile: outPath, atomically: true, encoding: .utf8)

let refresh = 1.0 / 120
let shown = frames.filter { !$0.1.isEmpty }
let torn = shown.filter { ($0.1.max()! - $0.1.min()!) > 0.5 }.count
let positions = shown.map { ($0.0, $0.1.sorted()[$0.1.count / 2]) }
guard let first = positions.first else { fail("no frame showed the rows' codes") }
// The direction the tape moves the rows, from the frames themselves.
let sign = (positions.last!.1 - first.1) < 0 ? -1.0 : 1.0
var changes: [(Double, Double)] = []
var backward = 0
var last = first.1
for (t, o) in positions {
    if (o - last) * sign < -0.25 { backward += 1 }
    if abs(o - last) > 0.25 { changes.append((t, o)) }
    last = o
}
// Within gestures: a gap over 100 ms is a pause between them. One across a
// step of a point or less is a slow coast's own pace (a pixel or a point at
// a time, refreshes apart, as zgx's and AppKit's coasts end), not a frame
// missed.
let gaps = zip(changes, changes.dropFirst())
    .filter { abs($1.1 - $0.1) > 1.01 }
    .map { ($1.0 - $0.0) * 1e3 }
    .filter { $0 < 100 }
let missed = gaps.map { max(0, Int(($0 / (refresh * 1e3)).rounded()) - 1) }.reduce(0, +)
var latency: [Double] = []
for (t, o) in changes {
    let moved = abs(o - first.1)
    if let event = due.first(where: { $0.1 >= moved - 0.25 }), t >= event.0 { latency.append((t - event.0) * 1e3) }
}
// Off a steady motion: the least-squares line through the positions while
// they move, the first and last half second out (an ease or a gesture's
// ends), each residual in ms of that line's motion.
var judder: [Double] = []
if let a = changes.first?.0, let b = changes.last?.0, b - a > 2 {
    let mid = changes.filter { $0.0 > a + 0.5 && $0.0 < b - 0.5 }
    let n = Double(mid.count)
    let (mt, mo) = (mid.map(\.0).reduce(0, +) / n, mid.map(\.1).reduce(0, +) / n)
    let slope = mid.map { ($0.0 - mt) * ($0.1 - mo) }.reduce(0, +) / mid.map { ($0.0 - mt) * ($0.0 - mt) }.reduce(0, +)
    if slope != 0 { judder = mid.map { abs(($0.1 - mo - slope * ($0.0 - mt)) / slope) * 1e3 } }
}
func pct(_ v: [Double], _ q: Double) -> Double {
    let s = v.sorted()
    return s.isEmpty ? -1 : s[min(s.count - 1, Int(q * Double(s.count)))]
}
// CPU while the rows moved.
let moving = max(1e-3, (changes.last?.0 ?? 0) - (changes.first?.0 ?? 0))
let appTime = appAfter.0 - appBefore.0
let summary: [String: Any] = [
    "cpu": appTime / moving * 100, "ws_cpu": (wsAfter - wsBefore) / moving * 100,
    "cpu_p": appTime > 0 ? (appAfter.1 - appBefore.1) / appTime * 100 : 0,
    "minstr": (appAfter.2 - appBefore.2) / Double(max(1, changes.count)) / 1e6,
    "frames": changes.count, "torn": torn, "backward": backward, "missed": missed,
    "p2p_p50": pct(gaps, 0.5), "p2p_p99": pct(gaps, 0.99), "p2p_max": gaps.max() ?? 0,
    "lat_p50": pct(latency, 0.5), "lat_p99": pct(latency, 0.99),
    "judder_p50": pct(judder, 0.5), "judder_p99": pct(judder, 0.99),
    "own_input_until": ownUntil,
]
let json = try! JSONSerialization.data(withJSONObject: summary, options: [.sortedKeys])
print(String(data: json, encoding: .utf8)!)
if touched { FileHandle.standardError.write("someone used the machine during the run: discard it\n".data(using: .utf8)!); exit(4) }
