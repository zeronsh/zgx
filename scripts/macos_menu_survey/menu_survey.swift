// What AppKit's menus do with the pointer and keys: how long a hovered
// item waits to open its submenu, how long an open one takes to give way to
// another, whether a pointer aiming at an open submenu across a sibling
// keeps it open (fast, slow, stopping on the sibling, heading away), and
// what Left, Right and Escape close. scripts/macos_menu_survey.py runs it.
//
//   menu_survey app            an NSMenu, popped up on `POP`, telling each
//                              open, close, highlight and choice with the
//                              time (systemUptime, the driver's clock too)
//   menu_survey drive <self>   launches `app`, finds the menu's items
//                              through accessibility, moves the real pointer
//                              and posts keys, and prints RESULT <json>
import AppKit
import ApplicationServices

func say(_ s: String) { print(s); fflush(stdout) }
func now() -> Double { ProcessInfo.processInfo.systemUptime }
func stamp() -> String { String(format: "%.4f", now()) }

// MARK: The menu

final class Log: NSObject, NSMenuDelegate {
    func menuWillOpen(_ menu: NSMenu) { say("OPEN \(menu.title) \(stamp())") }
    func menuDidClose(_ menu: NSMenu) { say("CLOSE \(menu.title) \(stamp())") }
    func menu(_ menu: NSMenu, willHighlight item: NSMenuItem?) {
        say("HL \(menu.title) \(item?.title ?? "-") \(stamp())")
    }
    @objc func chose(_ item: NSMenuItem) { say("CHOSE \(item.title) \(stamp())") }
}

func runApp() -> Never {
    let app = NSApplication.shared
    app.setActivationPolicy(.regular)
    let log = Log()
    func menu(_ title: String, _ items: [String], submenus: [String: NSMenu] = [:]) -> NSMenu {
        let menu = NSMenu(title: title)
        menu.autoenablesItems = false
        menu.delegate = log
        for title in items {
            let item = NSMenuItem(title: title, action: #selector(Log.chose(_:)), keyEquivalent: "")
            item.target = log
            item.submenu = submenus[title]
            menu.addItem(item)
        }
        return menu
    }
    // Submenus taller than the rows below their items, so that aiming at
    // their lower items crosses the next row.
    let beta = menu("Beta", (1...8).map { "Beta \($0)" })
    let gamma = menu("Gamma", (1...8).map { "Gamma \($0)" })
    let root = menu("Root", ["Alpha", "Beta", "Gamma", "Delta", "Epsilon", "Zeta"],
                    submenus: ["Beta": beta, "Gamma": gamma])
    let window = NSWindow(contentRect: NSRect(x: 200, y: 200, width: 640, height: 520),
                          styleMask: [.titled], backing: .buffered, defer: false)
    window.title = "menu survey"
    window.isReleasedWhenClosed = false
    window.makeKeyAndOrderFront(nil)
    app.activate(ignoringOtherApps: true)
    let view = window.contentView!
    func pop() {
        app.activate(ignoringOtherApps: true)
        window.makeKeyAndOrderFront(nil)
        // Where its top left is, in screen points from the top left (as
        // CGEvent's and accessibility's), for the driver to find it there.
        let at = NSPoint(x: 60, y: 480)
        let screen = window.convertPoint(toScreen: view.convert(at, to: nil))
        let top = NSScreen.screens[0].frame.height
        say("AT \(Int(screen.x)) \(Int(top - screen.y)) \(stamp())")
        say("POPPING \(stamp())")
        root.popUp(positioning: nil, at: at, in: view)
        say("POPPED \(stamp())")
    }
    Thread.detachNewThread {
        while let line = readLine() {
            switch line {
            case "POP": DispatchQueue.main.async { pop() }
            case "QUIT": exit(0)
            default: break
            }
        }
        exit(0)
    }
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { say("READY \(stamp())") }
    app.run()
    exit(0)
}

// MARK: The driver

final class Child {
    let process = Process()
    let input = Pipe()
    private var lines: [(String, [String])] = []
    private let lock = NSLock()
    init(_ path: String) {
        process.executableURL = URL(fileURLWithPath: path)
        process.arguments = ["app"]
        let out = Pipe()
        process.standardOutput = out
        process.standardInput = input
        process.standardError = FileHandle.nullDevice
        out.fileHandleForReading.readabilityHandler = { handle in
            guard let text = String(data: handle.availableData, encoding: .utf8) else { return }
            for line in text.split(separator: "\n") {
                say("  [app] \(line)")
                let words = line.split(separator: " ").map(String.init)
                self.lock.lock(); self.lines.append((String(line), words)); self.lock.unlock()
            }
        }
    }
    func send(_ command: String) { input.fileHandleForWriting.write((command + "\n").data(using: .utf8)!) }
    /// Its events of `kind` (OPEN, CLOSE, HL, CHOSE…) after `since`: the
    /// words after the kind, the last one the time.
    func events(_ kind: String, since: Double) -> [(words: [String], at: Double)] {
        lock.lock(); defer { lock.unlock() }
        return lines.compactMap { _, words in
            guard words.first == kind, let at = Double(words.last ?? ""), at >= since else { return nil }
            return (Array(words.dropFirst().dropLast()), at)
        }
    }
    /// When `kind` `title` first came after `since`, waiting up to `timeout`.
    func wait(_ kind: String, _ title: String, since: Double, timeout: Double = 3) -> Double? {
        let end = now() + timeout
        while now() < end {
            if let hit = events(kind, since: since).first(where: { $0.words.first == title }) { return hit.at }
            usleep(5_000)
        }
        return nil
    }
}

func attribute<T>(_ element: AXUIElement, _ name: String) -> T? {
    var value: CFTypeRef?
    guard AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success else { return nil }
    return value as? T
}
func children(_ element: AXUIElement) -> [AXUIElement] { attribute(element, kAXChildrenAttribute) ?? [] }
func role(_ element: AXUIElement) -> String { attribute(element, kAXRoleAttribute) ?? "" }
func frame(_ element: AXUIElement) -> CGRect? {
    guard let position: AXValue = attribute(element, kAXPositionAttribute),
          let size: AXValue = attribute(element, kAXSizeAttribute) else { return nil }
    var origin = CGPoint.zero, extent = CGSize.zero
    AXValueGetValue(position, .cgPoint, &origin)
    AXValueGetValue(size, .cgSize, &extent)
    return CGRect(origin: origin, size: extent)
}
/// A menu's items by title, in screen points from the top left (as
/// CGEvent's).
func items(_ menu: AXUIElement) -> [(String, CGRect, AXUIElement)] {
    children(menu).compactMap { item in
        guard role(item) == kAXMenuItemRole as String, let title: String = attribute(item, kAXTitleAttribute),
              let rect = frame(item) else { return nil }
        return (title, rect, item)
    }
}
func center(_ r: CGRect) -> CGPoint { CGPoint(x: r.midX, y: r.midY) }

func runDriver(_ binary: String) -> Never {
    guard AXIsProcessTrusted() else { say("STOP: not trusted for accessibility"); exit(3) }
    let app = Child(binary)
    try! app.process.run()
    let pid = app.process.processIdentifier
    let element = AXUIElementCreateApplication(pid)
    let launched = now()
    while app.events("READY", since: 0).isEmpty {
        if now() - launched > 10 { say("STOP: the app never said READY"); exit(4) }
        usleep(10_000)
    }
    var result: [String: Any] = [:]
    var notes: [String] = []
    var lastPop = 0.0
    var handles: [String: AXUIElement] = [:]

    func move(_ p: CGPoint) {
        CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: p, mouseButton: .left)?
            .post(tap: .cghidEventTap)
    }
    /// From `a` to `b` in `steps` moves over `seconds`; when it arrived.
    func glide(_ a: CGPoint, _ b: CGPoint, seconds: Double, steps: Int) -> Double {
        for i in 1...steps {
            let t = Double(i) / Double(steps)
            move(CGPoint(x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t))
            usleep(useconds_t(seconds / Double(steps) * 1_000_000))
        }
        return now()
    }
    func key(_ code: CGKeyCode) {
        for down in [true, false] {
            guard let event = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down) else { continue }
            if (123...126).contains(code) { event.flags = [.maskNumericPad, .maskSecondaryFn] }
            event.post(tap: .cghidEventTap)
        }
    }
    let (escape, left, right, down) = (CGKeyCode(53), CGKeyCode(123), CGKeyCode(124), CGKeyCode(125))
    let systemWide = AXUIElementCreateSystemWide()
    /// The menu holding what is at `point`, if a menu item is there.
    func menu(at point: CGPoint) -> AXUIElement? {
        var hit: AXUIElement?
        guard AXUIElementCopyElementAtPosition(systemWide, Float(point.x), Float(point.y), &hit) == .success,
              var element = hit else { return nil }
        for _ in 0..<6 {
            if role(element) == kAXMenuRole as String { return element }
            guard let parent: AXUIElement = attribute(element, kAXParentAttribute) else { return nil }
            element = parent
        }
        return nil
    }
    /// The popped up menu: the application's child, or what is just inside
    /// its top left corner.
    func rootMenu() -> AXUIElement? {
        if let child = children(element).first(where: { role($0) == kAXMenuRole as String }) { return child }
        guard let at = app.events("AT", since: 0).last, at.words.count == 2,
              let x = Double(at.words[0]), let y = Double(at.words[1]) else { return nil }
        return menu(at: CGPoint(x: x + 30, y: y + 10))
    }
    /// An open submenu of `item`: its child, or what is just past its right.
    func submenu(of item: AXUIElement) -> AXUIElement? {
        if let child = children(item).first(where: { role($0) == kAXMenuRole as String }) { return child }
        guard let rect = frame(item) else { return nil }
        return menu(at: CGPoint(x: rect.maxX + 30, y: rect.midY))
    }
    /// What accessibility shows, when the menu can't be found.
    func describe() -> String {
        let roles = children(element).map { role($0) }
        var hit = "none"
        if let at = app.events("AT", since: 0).last, at.words.count == 2,
           let x = Double(at.words[0]), let y = Double(at.words[1]) {
            var element: AXUIElement?
            if AXUIElementCopyElementAtPosition(systemWide, Float(x + 30), Float(y + 10), &element) == .success,
               let element {
                var pid: pid_t = 0
                AXUIElementGetPid(element, &pid)
                hit = "\(role(element)) of pid \(pid) at \(Int(x + 30)),\(Int(y + 10))"
            }
        }
        return "app children \(roles); at the menu's corner: \(hit)"
    }
    func sleep(_ seconds: Double) { usleep(useconds_t(seconds * 1_000_000)) }
    /// The root menu, popped up if it isn't, the pointer resting on Alpha
    /// and no submenu open; its items.
    func fresh() -> [String: CGRect]? {
        if rootMenu() == nil || app.events("POPPED", since: lastPop).count > 0 {
            let since = now()
            lastPop = since
            app.send("POP")
            guard app.wait("OPEN", "Root", since: since, timeout: 5) != nil else { return nil }
            sleep(0.4)
        }
        guard let menu = rootMenu() else {
            notes.append("no menu: " + describe())
            return nil
        }
        var rows: [String: CGRect] = [:]
        for (title, rect, item) in items(menu) { rows[title] = rect; handles[title] = item }
        guard let alpha = rows["Alpha"] else { return nil }
        move(center(alpha))
        sleep(0.9)
        return rows
    }
    func median(_ values: [Double]) -> Double? {
        let sorted = values.sorted()
        return sorted.isEmpty ? nil : sorted[sorted.count / 2]
    }
    func ms(_ seconds: Double?) -> Any { seconds.map { ($0 * 1000).rounded() } ?? NSNull() }

    // A hovered item opens its submenu after: (no other open), and an open
    // one closes after the pointer goes to an item without one.
    var opens: [Double] = [], closes: [Double] = []
    for _ in 0..<5 {
        guard let rows = fresh(), let beta = rows["Beta"], let alpha = rows["Alpha"] else { notes.append("open: no menu"); break }
        let moved = now(); move(center(beta))
        if let at = app.wait("OPEN", "Beta", since: moved) { opens.append(at - moved) }
        sleep(0.6)
        let back = now(); move(center(alpha))
        if let at = app.wait("CLOSE", "Beta", since: back) { closes.append(at - back) }
        sleep(0.6)
    }
    result["open_ms"] = opens.map { ($0 * 1000).rounded() }
    result["close_ms"] = closes.map { ($0 * 1000).rounded() }

    // From one open submenu's item straight to another's: when the first
    // closes, when the second opens.
    var switchClose: [Double] = [], switchOpen: [Double] = []
    for _ in 0..<5 {
        guard let rows = fresh(), let beta = rows["Beta"], let gamma = rows["Gamma"], let alpha = rows["Alpha"] else { break }
        let moved = now(); move(center(beta))
        guard app.wait("OPEN", "Beta", since: moved) != nil else { notes.append("switch: Beta never opened"); continue }
        sleep(0.6)
        let jumped = now(); move(center(gamma))
        if let at = app.wait("CLOSE", "Beta", since: jumped) { switchClose.append(at - jumped) }
        if let at = app.wait("OPEN", "Gamma", since: jumped) { switchOpen.append(at - jumped) }
        sleep(0.4)
        move(center(alpha)); _ = app.wait("CLOSE", "Gamma", since: jumped); sleep(0.4)
    }
    result["switch_close_ms"] = switchClose.map { ($0 * 1000).rounded() }
    result["switch_open_ms"] = switchOpen.map { ($0 * 1000).rounded() }

    // Aiming at Beta's submenu from its item, across Gamma's row, to an
    // item of the submenu lower than Gamma: fast, slow, stopping on Gamma
    // part of the way, and heading away from the submenu down to Delta.
    func aim(_ name: String, seconds: Double, steps: Int, stopShort: Bool = false, away: Bool = false) {
        var runs: [[String: Any]] = []
        for _ in 0..<3 {
            guard let rows = fresh(), let beta = rows["Beta"], let gamma = rows["Gamma"], let delta = rows["Delta"],
                  let alpha = rows["Alpha"] else { break }
            let opened = now(); move(center(beta))
            guard app.wait("OPEN", "Beta", since: opened) != nil, let item = handles["Beta"],
                  let sub = submenu(of: item) else { notes.append("\(name): Beta never opened"); continue }
            sleep(0.6)
            let subItems = items(sub)
            // The first of the submenu's items wholly below Gamma's row.
            guard let target = subItems.first(where: { $0.1.minY >= gamma.maxY + 2 }) else {
                notes.append("\(name): no submenu item below Gamma"); continue
            }
            let from = center(beta)
            var to = center(target.1)
            if stopShort {
                // On Gamma's row, 40% of the way across to the submenu.
                to = CGPoint(x: from.x + (target.1.minX - from.x) * 0.4, y: gamma.midY)
            }
            if away { to = center(delta) }
            let start = now()
            let arrived = glide(from, to, seconds: seconds, steps: steps)
            sleep(1.2)
            let closedBeta = app.events("CLOSE", since: start).first { $0.words.first == "Beta" }?.at
            let openedGamma = app.events("OPEN", since: start).first { $0.words.first == "Gamma" }?.at
            let rootLit = app.events("HL", since: start).filter { $0.words.first == "Root" }.map { $0.words.dropFirst().joined(separator: " ") }
            let subLit = app.events("HL", since: start).filter { $0.words.first == "Beta" }.map { $0.words.dropFirst().joined(separator: " ") }
            runs.append([
                "target": stopShort ? "Gamma" : away ? "Delta" : target.0,
                "beta_closed_ms_after_arriving": ms(closedBeta.map { $0 - arrived }),
                "gamma_opened_ms_after_arriving": ms(openedGamma.map { $0 - arrived }),
                "root_highlights": rootLit,
                "submenu_highlights": subLit,
            ])
            move(center(alpha)); sleep(0.8)
        }
        result[name] = runs
    }
    aim("aim_fast", seconds: 0.15, steps: 15)
    aim("aim_slow", seconds: 1.5, steps: 60)
    aim("aim_stop_on_sibling", seconds: 0.1, steps: 10, stopShort: true)
    aim("away_to_delta", seconds: 0.1, steps: 10, away: true)

    // Keys: Down from Alpha to Beta (does the highlight alone open it?),
    // Right opens it, Left closes it alone, Right again and Escape: what
    // closes. And Escape with the pointer in a submenu hover opened.
    if let rows = fresh(), let beta = rows["Beta"] {
        _ = beta
        let downAt = now(); key(down)
        sleep(1.0)
        result["down_highlight_opens"] = app.events("OPEN", since: downAt).contains { $0.words.first == "Beta" }
        let rightAt = now(); key(right)
        result["right_open_ms"] = ms(app.wait("OPEN", "Beta", since: rightAt).map { $0 - rightAt })
        sleep(0.5)
        let leftAt = now(); key(left)
        sleep(0.6)
        result["left_closes"] = app.events("CLOSE", since: leftAt).map { $0.words.first ?? "" }
        key(right); sleep(0.6)
        let escapeAt = now(); key(escape)
        sleep(0.8)
        result["escape_in_keyboard_submenu_closes"] = app.events("CLOSE", since: escapeAt).map { $0.words.first ?? "" }
    } else { notes.append("keys: no menu") }
    if let rows = fresh(), let beta = rows["Beta"] {
        let moved = now(); move(center(beta))
        if app.wait("OPEN", "Beta", since: moved) != nil, let item = handles["Beta"], let sub = submenu(of: item),
           let first = items(sub).first {
            sleep(0.5)
            move(center(first.1)); sleep(0.6)
            let escapeAt = now(); key(escape)
            sleep(0.8)
            result["escape_in_hovered_submenu_closes"] = app.events("CLOSE", since: escapeAt).map { $0.words.first ?? "" }
        } else { notes.append("escape: Beta never opened") }
    }
    result["open_median_ms"] = ms(median(opens))
    result["close_median_ms"] = ms(median(closes))
    result["switch_close_median_ms"] = ms(median(switchClose))
    result["switch_open_median_ms"] = ms(median(switchOpen))
    result["notes"] = notes
    result["macos"] = ProcessInfo.processInfo.operatingSystemVersionString
    app.send("QUIT")
    let data = try! JSONSerialization.data(withJSONObject: result, options: [.sortedKeys])
    say("RESULT " + String(data: data, encoding: .utf8)!)
    exit(opens.isEmpty ? 5 : 0)
}

let args = CommandLine.arguments
switch args.dropFirst().first {
case "app": runApp()
case "drive" where args.count > 2: runDriver(args[2])
default: say("usage: menu_survey app | drive <menu_survey>"); exit(2)
}
