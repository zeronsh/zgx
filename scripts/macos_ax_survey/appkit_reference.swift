// AppKit's own controls, named as the `atspi_text` example's are, for
// `macos_ax_survey.py` to read through accessibility beside zgx's: what
// VoiceOver gets of NSTextField, NSTextView, NSSecureTextField and the
// standard controls.
//
//     swiftc -O scripts/macos_ax_survey/appkit_reference.swift -o /tmp/appkit_reference
//     /tmp/appkit_reference [seconds]
import AppKit

let entryText = "Hello world. Second sentence here."
let viewText = "First line of text.\nSecond line, which is a little longer than the first.\nThird."

/// A table of rows "Row 1" to "Row 30", one chosen at a time, as an app's
/// list is in AppKit (a SwiftUI List is one too).
final class Rows: NSObject, NSTableViewDataSource, NSTableViewDelegate {
    func numberOfRows(in tableView: NSTableView) -> Int { 30 }

    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
        let cell = NSTableCellView()
        let field = NSTextField(labelWithString: "Row \(row + 1)")
        field.translatesAutoresizingMaskIntoConstraints = false
        cell.addSubview(field)
        cell.textField = field
        NSLayoutConstraint.activate([
            field.leadingAnchor.constraint(equalTo: cell.leadingAnchor, constant: 8),
            field.centerYAnchor.constraint(equalTo: cell.centerYAnchor),
        ])
        return cell
    }
}

final class Delegate: NSObject, NSApplicationDelegate {
    var window: NSWindow!
    let rows = Rows()

    func applicationDidFinishLaunching(_ notification: Notification) {
        window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 900, height: 840),
            styleMask: [.titled, .closable], backing: .buffered, defer: false)
        window.title = "AppKit text survey"
        // The key view loop as AppKit works it out from the views' places,
        // as a window from a nib has it: Tab goes on past each control.
        window.autorecalculatesKeyViewLoop = true
        let stack = NSStackView()
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 8
        stack.edgeInsets = NSEdgeInsets(top: 16, left: 16, bottom: 16, right: 16)

        let heading = NSTextField(labelWithString: "Survey")
        heading.font = .boldSystemFont(ofSize: 22)
        stack.addArrangedSubview(heading)

        let rich = NSMutableAttributedString(string: "Plain bold and struck end")
        rich.addAttribute(.font, value: NSFont.systemFont(ofSize: 13), range: NSRange(location: 0, length: 25))
        rich.addAttribute(.font, value: NSFont.boldSystemFont(ofSize: 13), range: NSRange(location: 6, length: 4))
        rich.addAttribute(.strikethroughStyle, value: NSUnderlineStyle.single.rawValue, range: NSRange(location: 15, length: 6))
        stack.addArrangedSubview(NSTextField(labelWithAttributedString: rich))

        let entry = NSTextField(string: entryText)
        entry.setAccessibilityLabel("Survey entry")
        entry.widthAnchor.constraint(equalToConstant: 420).isActive = true
        stack.addArrangedSubview(entry)

        let scroll = NSTextView.scrollableTextView()
        let view = scroll.documentView as! NSTextView
        view.string = viewText
        view.setAccessibilityLabel("Survey text view")
        scroll.widthAnchor.constraint(equalToConstant: 420).isActive = true
        scroll.heightAnchor.constraint(equalToConstant: 96).isActive = true
        stack.addArrangedSubview(scroll)

        let password = NSSecureTextField(string: "secret")
        password.setAccessibilityLabel("Survey password")
        password.widthAnchor.constraint(equalToConstant: 420).isActive = true
        stack.addArrangedSubview(password)

        stack.addArrangedSubview(NSButton(title: "Survey button", target: nil, action: nil))
        stack.addArrangedSubview(NSButton(checkboxWithTitle: "Survey check", target: nil, action: nil))

        let scale = NSSlider(value: 40, minValue: 0, maxValue: 100, target: nil, action: nil)
        scale.setAccessibilityLabel("Survey scale")
        scale.widthAnchor.constraint(equalToConstant: 300).isActive = true
        stack.addArrangedSubview(scale)

        // A stepper as AppKit apps make one: a field beside an NSStepper.
        let spin = NSStepper()
        spin.minValue = 0
        spin.maxValue = 10
        spin.increment = 1
        spin.integerValue = 3
        spin.setAccessibilityLabel("Survey spin")
        let spinField = NSTextField(string: "3")
        spinField.setAccessibilityLabel("Survey spin field")
        spinField.widthAnchor.constraint(equalToConstant: 60).isActive = true
        let spinRow = NSStackView(views: [spinField, spin])
        stack.addArrangedSubview(spinRow)

        let one = NSButton(radioButtonWithTitle: "One", target: self, action: #selector(radio(_:)))
        let two = NSButton(radioButtonWithTitle: "Two", target: self, action: #selector(radio(_:)))
        one.state = .on
        let radios = NSStackView(views: [one, two])
        radios.setAccessibilityElement(true)
        radios.setAccessibilityRole(.radioGroup)
        radios.setAccessibilityLabel("Survey choice")
        stack.addArrangedSubview(radios)

        let tabs = NSTabView()
        for title in ["Tab one", "Tab two"] {
            let item = NSTabViewItem(identifier: title)
            item.label = title
            item.view = NSTextField(labelWithString: title + " page")
            tabs.addTabViewItem(item)
        }
        tabs.setAccessibilityLabel("Survey tabs")
        tabs.widthAnchor.constraint(equalToConstant: 300).isActive = true
        tabs.heightAnchor.constraint(equalToConstant: 80).isActive = true
        stack.addArrangedSubview(tabs)

        let drop = NSPopUpButton(frame: .zero, pullsDown: false)
        drop.addItems(withTitles: ["Apple", "Pear"])
        drop.setAccessibilityLabel("Survey drop down")
        stack.addArrangedSubview(drop)

        let combo = NSComboBox()
        combo.addItems(withObjectValues: ["Oslo"])
        combo.stringValue = "Os"
        combo.setAccessibilityLabel("Survey combo")
        combo.widthAnchor.constraint(equalToConstant: 200).isActive = true
        stack.addArrangedSubview(combo)

        let progress = NSProgressIndicator()
        progress.isIndeterminate = false
        progress.minValue = 0
        progress.maxValue = 1
        progress.doubleValue = 0.5
        progress.setAccessibilityLabel("Survey progress")
        progress.widthAnchor.constraint(equalToConstant: 300).isActive = true
        stack.addArrangedSubview(progress)

        // Beside them, as zgx's example has them: the list.
        let table = NSTableView()
        let column = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("row"))
        column.width = 180
        table.addTableColumn(column)
        table.headerView = nil
        table.rowHeight = 28
        table.allowsMultipleSelection = false
        table.dataSource = rows
        table.delegate = rows
        table.setAccessibilityLabel("Survey list")
        let tableScroll = NSScrollView()
        tableScroll.documentView = table
        tableScroll.hasVerticalScroller = true
        tableScroll.widthAnchor.constraint(equalToConstant: 200).isActive = true
        tableScroll.heightAnchor.constraint(equalToConstant: 168).isActive = true
        let side = NSStackView(views: [tableScroll])
        side.orientation = .vertical
        side.alignment = .leading
        side.edgeInsets = NSEdgeInsets(top: 16, left: 16, bottom: 16, right: 16)
        let both = NSStackView(views: [stack, side])
        both.orientation = .horizontal
        both.alignment = .top
        window.contentView = both
        window.center()
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        window.makeFirstResponder(entry)
    }

    @objc func radio(_ sender: NSButton) {}
}

let seconds = CommandLine.arguments.count > 1 ? Double(CommandLine.arguments[1])! : 60
let app = NSApplication.shared
app.setActivationPolicy(.regular)
// An Edit menu, as every app has: Command+A, C, V and X are its key
// equivalents, so without it they do nothing in a field.
let menu = NSMenu()
let appItem = NSMenuItem()
appItem.submenu = NSMenu()
appItem.submenu!.addItem(withTitle: "Quit", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
menu.addItem(appItem)
let editItem = NSMenuItem()
let edit = NSMenu(title: "Edit")
for (title, action, key) in [("Undo", Selector(("undo:")), "z"), ("Cut", #selector(NSText.cut(_:)), "x"),
                             ("Copy", #selector(NSText.copy(_:)), "c"), ("Paste", #selector(NSText.paste(_:)), "v"),
                             ("Select All", #selector(NSText.selectAll(_:)), "a")] {
    edit.addItem(withTitle: title, action: action, keyEquivalent: key)
}
editItem.submenu = edit
menu.addItem(editItem)
app.mainMenu = menu
let delegate = Delegate()
app.delegate = delegate
DispatchQueue.main.asyncAfter(deadline: .now() + seconds) { NSApp.terminate(nil) }
app.run()
