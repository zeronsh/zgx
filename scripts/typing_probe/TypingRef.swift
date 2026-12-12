import AppKit
// TypingRef field | editor: AppKit's reference for scripts/macos_typing_probe.swift.
// A window as zgx's typing scenes (scripts/typing_probe/field, editor): an
// NSTextField (`field`) or an NSTextView in a scroll view (`editor`), 860
// points wide, focused, its text light (#e6e6e6) in the system font at 14
// points on a dark ground, its caret in the ground's colour and no focus
// ring, so what typing changes on screen is the glyphs alone.
let mode = CommandLine.arguments.dropFirst().first ?? "field"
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
    content.addSubview(field)
    window.makeKeyAndOrderFront(nil)
    window.makeFirstResponder(field)
    // The field edits through the window's field editor: its caret.
    (window.fieldEditor(true, for: field) as? NSTextView)?.insertionPointColor = bg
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
default:
    print("unknown mode \(mode): field or editor"); exit(2)
}
app.activate(ignoringOtherApps: true)
print("ready pid \(getpid())"); fflush(stdout)
app.run()
