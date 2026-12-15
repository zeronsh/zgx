import AppKit
// StripesRef TAPE: AppKit's reference for scripts/macos_scroll_probe.swift.
// An NSScrollView over an NSTableView of 4,096 rows 40 pt tall, each with its
// index as 12 cells of 8 pt (black 0, white 1, most significant first) and a
// line of text, as the stripes scene has. On SIGUSR1 it plays TAPE (a zgx
// wheel tape: `ms pixel dx dy phase`) into its window, each event a
// continuous pixel scroll with its phase (or, `ms lines dx dy`, a wheel's
// notches, lines with no phase, as a mouse's come), posted to its own process at its
// time from the start, and prints the start on the host clock ("tape from
// host time S s").
//
// StripesRef anim-scroll | anim-move: on SIGUSR1, a steady animation instead,
// 9,600 points in 10 s, linear, its start printed the same way. anim-scroll
// animates the scroll view's offset (its clip view's animator, AppKit's own
// animated scroll); anim-move moves a column of 260 such rows, not a table,
// by a Core Animation animation of its layer's position, which the render
// server plays without the app.
let tapePath = CommandLine.arguments[1]
let WORDS = ["the", "frame", "layout", "scroll", "reply", "measured", "row", "builds", "ahead", "of", "view", "and"]
let bg = NSColor(srgbRed: 0x3a / 255, green: 0x3a / 255, blue: 0x3a / 255, alpha: 1)

final class Cell: NSView {
    let cells: [CALayer] = (0..<12).map { _ in CALayer() }
    let label = NSTextField(labelWithString: "")
    var row = -1 {
        didSet {
            CATransaction.begin(); CATransaction.setDisableActions(true)
            for b in 0..<12 {
                let on = (row >> (11 - b)) & 1 == 1
                cells[b].backgroundColor = on ? NSColor.white.cgColor : NSColor.black.cgColor
            }
            CATransaction.commit()
            let text = (1...14).map { WORDS[(row * 7 + $0 * 13) % WORDS.count] }.joined(separator: " ")
            label.stringValue = "\(row): \(text)"
        }
    }
    override init(frame: NSRect) {
        super.init(frame: frame)
        wantsLayer = true
        for (b, c) in cells.enumerated() {
            c.frame = CGRect(x: CGFloat(b) * 8, y: 0, width: 8, height: 40)
            layer!.addSublayer(c)
        }
        label.font = .systemFont(ofSize: 14)
        label.textColor = NSColor(srgbRed: 0xe6 / 255, green: 0xe6 / 255, blue: 0xe6 / 255, alpha: 1)
        addSubview(label)
    }
    required init?(coder: NSCoder) { fatalError() }
    override var isFlipped: Bool { true }
    override func layout() {
        super.layout()
        label.sizeToFit()
        label.frame.origin = CGPoint(x: 96 + 12, y: (40 - label.frame.height) / 2)
    }
}

final class Source: NSObject, NSTableViewDataSource, NSTableViewDelegate {
    func numberOfRows(in tableView: NSTableView) -> Int { 4096 }
    func tableView(_ tableView: NSTableView, heightOfRow row: Int) -> CGFloat { 40 }
    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
        let id = NSUserInterfaceItemIdentifier("stripe")
        let cell = tableView.makeView(withIdentifier: id, owner: nil) as? Cell ?? { let c = Cell(); c.identifier = id; return c }()
        cell.row = row
        return cell
    }
    func tableView(_ tableView: NSTableView, shouldSelectRow row: Int) -> Bool { false }
}

let app = NSApplication.shared
app.setActivationPolicy(.regular)
let window = NSWindow(contentRect: NSRect(x: 100, y: 100, width: 900, height: 700), styleMask: [.titled, .closable, .resizable], backing: .buffered, defer: false)
window.title = "stripes"
window.appearance = NSAppearance(named: .darkAqua)
let scroll = NSScrollView(frame: window.contentView!.bounds)
scroll.autoresizingMask = [.width, .height]
scroll.hasVerticalScroller = true
scroll.backgroundColor = bg
let table = NSTableView()
table.headerView = nil
table.intercellSpacing = .zero
// Its rows' height, as a table of rows all alike has it: a wheel's line
// scrolls a row (the default, 24, scrolled 24 points a line here).
table.rowHeight = 40
table.backgroundColor = bg
table.style = .plain
table.selectionHighlightStyle = .none
let column = NSTableColumn(identifier: .init("c"))
column.width = 900
table.addTableColumn(column)
let source = Source()
table.dataSource = source
table.delegate = source
scroll.documentView = table
final class Column: NSView { override var isFlipped: Bool { true } }
let moving = Column(frame: NSRect(x: 0, y: 700 - 260 * 40, width: 900, height: 260 * 40))
if tapePath == "anim-move" {
    window.contentView!.wantsLayer = true
    window.contentView!.layer!.backgroundColor = bg.cgColor
    window.contentView!.layer!.masksToBounds = true
    moving.wantsLayer = true
    for i in 1...260 {
        let cell = Cell(frame: NSRect(x: 0, y: (i - 1) * 40, width: 900, height: 40))
        cell.row = i
        moving.addSubview(cell)
    }
    window.contentView!.addSubview(moving)
} else {
    window.contentView!.addSubview(scroll)
}
window.makeKeyAndOrderFront(nil)
app.activate(ignoringOtherApps: true)

struct Event { let at: Double; let dy: Int32; let phase: Int64; let lines: Bool }
func readTape() -> [Event] {
    let text = (try? String(contentsOfFile: tapePath, encoding: .utf8)) ?? ""
    return text.split(separator: "\n").compactMap { line in
        if line.hasPrefix("#") { return nil }
        let p = line.split(separator: " ")
        guard p.count >= 5, p[1] == "pixel" || p[1] == "lines", let at = Double(p[0]), let dy = Double(p[3]) else { return nil }
        if p[1] == "lines" { return Event(at: at, dy: Int32(dy.rounded()), phase: 0, lines: true) }
        // CGScrollPhase: began 1, changed 2, ended 4.
        let phase: Int64 = p[4] == "started" ? 1 : p[4] == "ended" ? 4 : 2
        return Event(at: at, dy: Int32(dy.rounded()), phase: phase, lines: false)
    }
}
// A source of its own, for the events it posts.
let privateSource = CGEventSource(stateID: .privateState)
// The tape's events, each at its time from the start, from a thread of their
// own as a trackpad's come, whatever the main thread is doing: posted to
// this process alone, through the window server (AppKit's responsive
// scrolling takes a gesture from there), never to the system's input. Needs
// the right to post events, which it only checks.
func play() {
    let events = readTape()
    // At the window's centre (global, top-left origin), for this window.
    let frame = window.frame
    let point = CGPoint(x: frame.midX, y: NSScreen.screens[0].frame.maxY - frame.midY)
    let number = Int64(window.windowNumber)
    var tb = mach_timebase_info_data_t(); mach_timebase_info(&tb)
    Thread.detachNewThread {
        let start = mach_absolute_time()
        let host = Double(start) * Double(tb.numer) / Double(tb.denom) / 1e9
        print(String(format: "tape from host time %.6f s, %d events", host, events.count)); fflush(stdout)
        for e in events {
            mach_wait_until(start + UInt64(e.at * 1e6 * Double(tb.denom) / Double(tb.numer)))
            guard let cg = CGEvent(scrollWheelEvent2Source: privateSource, units: e.lines ? .line : .pixel, wheelCount: 1, wheel1: e.dy, wheel2: 0, wheel3: 0) else { continue }
            if !e.lines {
                cg.setIntegerValueField(.scrollWheelEventIsContinuous, value: 1)
                cg.setIntegerValueField(.scrollWheelEventScrollPhase, value: e.phase)
            }
            cg.location = point
            // The window it goes to (field 51, the event's window number: the
            // public "under the pointer" fields leave it without one, and
            // AppKit drops it).
            cg.setIntegerValueField(CGEventField(rawValue: 51)!, value: number)
            cg.timestamp = clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
            cg.postToPid(getpid())
        }
    }
}
// A posted event lands where the real pointer is, which the reference never
// moves: the scroll view under the window's centre gets the window's, as it
// would there. Its responsive scrolling then tracks the gesture itself.
NSEvent.addLocalMonitorForEvents(matching: .scrollWheel) { event in
    guard event.window === window else { return event }
    if ProcessInfo.processInfo.environment["STRIPES_LOG"] != nil {
        print(String(format: "wheel %.6f dy %.3f sdy %.3f precise %d phase %lu momentum %lu", event.timestamp, event.deltaY, event.scrollingDeltaY, event.hasPreciseScrollingDeltas ? 1 : 0, event.phase.rawValue, event.momentumPhase.rawValue)); fflush(stdout)
    }
    scroll.scrollWheel(with: event)
    return nil
}
guard CGPreflightPostEventAccess() else {
    print("no permission to post events (it never asks)"); exit(3)
}
signal(SIGUSR1, SIG_IGN)
let sigusr = DispatchSource.makeSignalSource(signal: SIGUSR1, queue: .main)
func hostNow() -> Double {
    var tb = mach_timebase_info_data_t(); mach_timebase_info(&tb)
    return Double(mach_absolute_time()) * Double(tb.numer) / Double(tb.denom) / 1e9
}
// The steady animations, each 9,600 points in 10 s, linear.
func animate() {
    print(String(format: "tape from host time %.6f s, an animation", hostNow())); fflush(stdout)
    if tapePath == "anim-scroll" {
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 10
            context.timingFunction = CAMediaTimingFunction(name: .linear)
            scroll.contentView.animator().setBoundsOrigin(NSPoint(x: 0, y: 9600))
        }
    } else {
        let layer = moving.layer!
        let from = layer.position
        let to = CGPoint(x: from.x, y: from.y + 9600)
        let move = CABasicAnimation(keyPath: "position")
        move.fromValue = from
        move.toValue = to
        move.duration = 10
        move.timingFunction = CAMediaTimingFunction(name: .linear)
        CATransaction.begin(); CATransaction.setDisableActions(true)
        layer.position = to
        layer.add(move, forKey: "move")
        CATransaction.commit()
    }
}
sigusr.setEventHandler { if tapePath.hasPrefix("anim-") { animate() } else { play() } }
sigusr.resume()
print("ready pid \(getpid())"); fflush(stdout)
app.run()
