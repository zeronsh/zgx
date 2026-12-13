// AppKit's NSTextField and NSTextView, named and filled as the `atspi_text`
// example's entry and text view are, for `macos_ime_survey.py` to compose
// in beside zgx's. Both edit through a text view that writes each
// `firstRectForCharacterRange:actualRange:` an input method asks to stderr
// (the range asked, the one answered, the rect in Cocoa's screen points),
// as zgx's window does under `ZGX_PRESENT_LOG`: the field's editor is the
// window's field editor, made of the same class.
//
//     swiftc -O scripts/macos_ime_survey/ime_reference.swift -o /tmp/ime_reference
//     /tmp/ime_reference [seconds]
import AppKit

let entryText = "Hello world. Second sentence here."
let viewText = "First line of text.\nSecond line, which is a little longer than the first.\nThird."

/// A text view telling each place an input method asks for.
final class AskedTextView: NSTextView {
    override func firstRect(forCharacterRange range: NSRange, actualRange: NSRangePointer?) -> NSRect {
        var actual = NSRange(location: NSNotFound, length: 0)
        let rect = super.firstRect(forCharacterRange: range, actualRange: &actual)
        actualRange?.pointee = actual
        let line = "FIRSTRECT asked \(range.location) \(range.length) actual \(actual.location) \(actual.length) "
            + "rect \(rect.origin.x) \(rect.origin.y) \(rect.size.width) \(rect.size.height)\n"
        FileHandle.standardError.write(line.data(using: .utf8)!)
        return rect
    }
    // What the input method sends, as zgx's window writes it (`IMECALL`).
    func log(_ line: String) { FileHandle.standardError.write("IMECALL \(line)\n".data(using: .utf8)!) }
    func text(_ string: Any) -> String {
        (string as? NSAttributedString)?.string ?? (string as? String) ?? "?"
    }
    override func setMarkedText(_ string: Any, selectedRange: NSRange, replacementRange: NSRange) {
        log("marked \(String(reflecting: text(string))) selected \(selectedRange.location) \(selectedRange.length) "
            + "replacing \(replacementRange.location) \(replacementRange.length)")
        super.setMarkedText(string, selectedRange: selectedRange, replacementRange: replacementRange)
    }
    override func unmarkText() {
        log("unmark")
        super.unmarkText()
    }
    // Every question the input method asks the text view (`CLIENT` lines,
    // as zgx's window writes them under `ZGX_PRESENT_LOG`): only those
    // asked through the input context, not AppKit's own.
    func client(_ line: String) {
        let stack = Thread.callStackSymbols
        guard stack.contains(where: { $0.contains("NSTextInputContext") || $0.contains("IMK") }) else { return }
        FileHandle.standardError.write("CLIENT \(line)\n".data(using: .utf8)!)
    }
    override func selectedRange() -> NSRange {
        let r = super.selectedRange()
        client("selectedRange -> \(r.location) \(r.length)")
        return r
    }
    override func markedRange() -> NSRange {
        let r = super.markedRange()
        client("markedRange -> \(r.location) \(r.length)")
        return r
    }
    override func hasMarkedText() -> Bool {
        let has = super.hasMarkedText()
        client("hasMarkedText -> \(has)")
        return has
    }
    override func attributedSubstring(forProposedRange range: NSRange, actualRange: NSRangePointer?)
        -> NSAttributedString? {
        let s = super.attributedSubstring(forProposedRange: range, actualRange: actualRange)
        client("attributedSubstring \(range.location) \(range.length) -> \(String(reflecting: s?.string))")
        return s
    }
    override func characterIndex(for point: NSPoint) -> Int {
        let i = super.characterIndex(for: point)
        client("characterIndex -> \(i)")
        return i
    }
    override func validAttributesForMarkedText() -> [NSAttributedString.Key] {
        client("validAttributesForMarkedText")
        return super.validAttributesForMarkedText()
    }
    override func attributedString() -> NSAttributedString {
        client("attributedString")
        return super.attributedString()
    }
    override func baselineDeltaForCharacter(at index: Int) -> CGFloat {
        let d = super.baselineDeltaForCharacter(at: index)
        client("baselineDelta \(index) -> \(d)")
        return d
    }
    override func windowLevel() -> Int {
        client("windowLevel")
        return super.windowLevel()
    }
    override func fractionOfDistanceThroughGlyph(for point: NSPoint) -> CGFloat {
        client("fractionOfDistanceThroughGlyph")
        return super.fractionOfDistanceThroughGlyph(for: point)
    }
    override func drawsVerticallyForCharacter(at index: Int) -> Bool {
        client("drawsVertically \(index)")
        return super.drawsVerticallyForCharacter(at: index)
    }
    // The input context, telling each time the view says its characters
    // moved (`invalidateCharacterCoordinates`) and from where in AppKit.
    lazy var loggingContext: NSTextInputContext = LoggingContext(client: self)
    override var inputContext: NSTextInputContext? { loggingContext }
    override func insertText(_ string: Any, replacementRange: NSRange) {
        log("insert \(String(reflecting: text(string))) marked \(hasMarkedText()) enabled true "
            + "replacing \(replacementRange.location) \(replacementRange.length)")
        super.insertText(string, replacementRange: replacementRange)
    }
}

/// An input context telling each `invalidateCharacterCoordinates` and the
/// AppKit frames that sent it.
final class LoggingContext: NSTextInputContext {
    override func invalidateCharacterCoordinates() {
        let frames = Thread.callStackSymbols.dropFirst().prefix(6).map { frame -> String in
            let parts = frame.split(separator: " ", omittingEmptySubsequences: true)
            let symbol = parts.dropFirst(3).joined(separator: " ")
            return symbol.components(separatedBy: " + ").first ?? frame
        }
        FileHandle.standardError.write("CLIENT invalidate from \(frames.joined(separator: " < "))\n".data(using: .utf8)!)
        super.invalidateCharacterCoordinates()
    }
}

final class Delegate: NSObject, NSApplicationDelegate, NSWindowDelegate {
    var window: NSWindow!
    let fieldEditor: AskedTextView = {
        let editor = AskedTextView()
        editor.isFieldEditor = true
        return editor
    }()

    func windowWillReturnFieldEditor(_ sender: NSWindow, to client: Any?) -> Any? {
        client is NSTextField ? fieldEditor : nil
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 640, height: 320),
            styleMask: [.titled, .closable], backing: .buffered, defer: false)
        window.title = "AppKit IME survey"
        window.delegate = self
        let stack = NSStackView()
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 8
        stack.edgeInsets = NSEdgeInsets(top: 16, left: 16, bottom: 16, right: 16)

        let entry = NSTextField(string: entryText)
        entry.setAccessibilityLabel("Survey entry")
        entry.widthAnchor.constraint(equalToConstant: 420).isActive = true
        stack.addArrangedSubview(entry)

        let scroll = NSScrollView()
        scroll.hasVerticalScroller = true
        let view = AskedTextView(frame: NSRect(x: 0, y: 0, width: 420, height: 96))
        view.isRichText = false
        view.autoresizingMask = [.width]
        view.textContainer?.widthTracksTextView = true
        view.string = viewText
        view.font = .systemFont(ofSize: NSFont.systemFontSize)
        view.setAccessibilityLabel("Survey text view")
        scroll.documentView = view
        scroll.widthAnchor.constraint(equalToConstant: 420).isActive = true
        scroll.heightAnchor.constraint(equalToConstant: 96).isActive = true
        stack.addArrangedSubview(scroll)

        window.contentView = stack
        window.center()
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        window.makeFirstResponder(entry)
    }
}

let seconds = CommandLine.arguments.count > 1 ? Double(CommandLine.arguments[1])! : 120
let app = NSApplication.shared
app.setActivationPolicy(.regular)
let menu = NSMenu()
let appItem = NSMenuItem()
appItem.submenu = NSMenu()
appItem.submenu!.addItem(withTitle: "Quit", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
menu.addItem(appItem)
app.mainMenu = menu
let delegate = Delegate()
app.delegate = delegate
DispatchQueue.main.asyncAfter(deadline: .now() + seconds) { NSApp.terminate(nil) }
app.run()
