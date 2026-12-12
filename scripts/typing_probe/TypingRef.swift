import AppKit
// TypingRef field | editor [count]: AppKit's reference for scripts/macos_typing_probe.swift.
// A window as zgx's typing scenes (scripts/typing_probe/field, editor): an
// NSTextField (`field`) or an NSTextView in a scroll view (`editor`), 860
// points wide, focused, its text light (#e6e6e6) in the system font at 14
// points on a dark ground, its caret in the ground's colour and no focus
// ring, so what typing changes on screen is the glyphs alone. With a count,
// it starts with that many characters of the scenes' words, its caret in the
// middle.
let mode = CommandLine.arguments.dropFirst().first ?? "field"
let words = [
    "the", "window", "server", "shows", "a", "frame", "each", "refresh", "and",
    "text", "wraps", "at", "its", "width", "while", "keys", "come", "in", "from",
    "one", "process", "alone", "so", "nothing", "else", "moves", "on", "screen",
]
let prefill: String = {
    guard let count = CommandLine.arguments.dropFirst(2).first.flatMap({ Int($0) }) else { return "" }
    var out: [String] = [], length = 0, i = 0
    while length < count {
        let word = words[(i * 7) % words.count]
        out.append(word)
        length += word.count + 1
        i += 1
    }
    return out.joined(separator: " ")
}()
let middle = NSRange(location: prefill.utf16.count / 2, length: 0)
let bg = NSColor(srgbRed: 0x1e / 255, green: 0x1e / 255, blue: 0x1e / 255, alpha: 1)
let fg = NSColor(srgbRed: 0xe6 / 255, green: 0xe6 / 255, blue: 0xe6 / 255, alpha: 1)
let font = NSFont.systemFont(ofSize: 14)

let app = NSApplication.shared
app.setActivationPolicy(.regular)
let window = NSWindow(contentRect: NSRect(x: 100, y: 100, width: 900, height: 400), styleMask: [.titled, .closable, .resizable], backing: .buffered, defer: false)
window.title = "typing"
window.appearance = NSAppearance(named: .darkAqua)
window.backgroundColor = bg
let content = window.contentView!

switch mode {
case "field":
    let field = NSTextField(frame: NSRect(x: 20, y: 400 - 20 - 36, width: 860, height: 36))
    field.isBordered = false
    field.drawsBackground = false
    field.focusRingType = .none
    field.font = font
    field.textColor = fg
    field.cell?.usesSingleLineMode = true
    field.cell?.isScrollable = true
    field.stringValue = prefill
    content.addSubview(field)
    window.makeKeyAndOrderFront(nil)
    window.makeFirstResponder(field)
    // The field edits through the window's field editor: its caret.
    let editor = window.fieldEditor(true, for: field) as? NSTextView
    editor?.insertionPointColor = bg
    if !prefill.isEmpty {
        editor?.setSelectedRange(middle)
        editor?.scrollRangeToVisible(middle)
    }
case "editor":
    let scroll = NSScrollView(frame: NSRect(x: 20, y: 400 - 20 - 300, width: 860, height: 300))
    scroll.drawsBackground = false
    scroll.hasVerticalScroller = true
    scroll.autohidesScrollers = true
    scroll.focusRingType = .none
    let text = NSTextView(frame: scroll.contentView.bounds)
    text.autoresizingMask = [.width]
    text.drawsBackground = false
    text.font = font
    text.textColor = fg
    text.insertionPointColor = bg
    text.focusRingType = .none
    text.isRichText = false
    text.isAutomaticQuoteSubstitutionEnabled = false
    text.isAutomaticTextReplacementEnabled = false
    text.isAutomaticSpellingCorrectionEnabled = false
    text.isContinuousSpellCheckingEnabled = false
    text.typingAttributes = [.font: font, .foregroundColor: fg]
    scroll.documentView = text
    content.addSubview(scroll)
    window.makeKeyAndOrderFront(nil)
    window.makeFirstResponder(text)
    if !prefill.isEmpty {
        text.string = prefill
        text.setSelectedRange(middle)
        text.scrollRangeToVisible(middle)
    }
default:
    print("unknown mode \(mode): field or editor"); exit(2)
}
app.activate(ignoringOtherApps: true)
print("ready pid \(getpid())"); fflush(stdout)
app.run()
