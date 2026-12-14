package mail

import "core:fmt"
import "core:strings"
import ui "lib:zgx"

Record :: ui.Record(Message)

commands :: proc() {
	ui.command({id = "new", title = "New Message", menu = "File", key = "cmd+n", run = proc() {compose()}})
	ui.command({id = "settings", title = "Settings…", menu = "File", key = "cmd+,", run = proc() {ui.set(settings_open, true)}})
	ui.command({id = "receive", title = "Get New Mail", menu = "Mailbox", key = "cmd+shift+n", run = receive})
	ui.command({id = "reply", title = "Reply", menu = "Message", key = "cmd+r", run = proc() {
		if rec := open_now(); rec != nil {reply(rec)}
	}})
	ui.window(settings_open, {title = "Settings", width = 420, height = 300}, proc(_: ui.Window_Id) -> ui.Node {return settings()})
	// The system's appearance, unless the settings choose one.
	ui.effect(proc() {
		switch ui.get(appearance) {
		case "system":
			ui.follow_system_theme([2]string{"zgx-dark", "zgx-light"})
		case "dark":
			ui.set_theme("zgx-dark")
		case:
			ui.set_theme("zgx-light")
		}
	})
}

divider :: proc() -> ui.Node {return ui.div({ui.w(1), ui.h_full(), ui.shrink(0), ui.bg(.Border_Subtle)})}

app :: proc() -> ui.Node {
	return ui.row({
		ui.ref(root), ui.w_full(), ui.h_full(), ui.color(.Text_Primary),
		ui.show(proc() -> bool {return laid_out() == .Wide}, proc() -> ui.Node {
			return ui.row({ui.h_full(), ui.shrink(0), sidebar(), divider()})
		}),
		// One pane at a time when narrow: the list, or the open message.
		ui.show(proc() -> bool {return laid_out() != .Narrow || ui.get(selected) == 0}, list_pane),
		ui.show(proc() -> bool {return laid_out() != .Narrow}, divider),
		ui.show(proc() -> bool {return laid_out() != .Narrow || ui.get(selected) != 0}, detail_pane),
		// The strip under the title bar moves the window: over the panes,
		// under the drawer and the composer.
		ui.div({ui.absolute(), ui.top(0), ui.left(0), ui.right(0), ui.h(36), ui.window_drag()}),
		// The mailboxes over the list, while the window is too narrow for them.
		ui.show(proc() -> bool {return ui.get(drawer) && laid_out() != .Wide}, proc() -> ui.Node {
			return ui.row({
				ui.absolute(), ui.top(0), ui.left(0), ui.bottom(0), ui.right(0),
				ui.row({ui.h_full(), ui.shrink(0), ui.shadow(.LG), sidebar()}),
				// A click beside it closes it.
				ui.div({ui.grow(1), ui.h_full(), ui.on_click(proc() {ui.set(drawer, false)})}),
			})
		}),
		compose_sheet(),
	})
}

// The mailboxes, with how many unread messages each holds.
boxes := BOXES
mailbox_row :: proc(name: ^string) -> ui.Node {
	return ui.row({
		// A choice among the mailboxes, as assistive technology reads it.
		ui.aria_role("option"),
		ui.selected(proc(name: ^string) -> bool {return ui.get(mailbox) == name^}, name),
		ui.h(30), ui.px(10), ui.rounded(6), ui.items(.Center), ui.gap(8),
		ui.reactive_style(proc(data: rawptr) -> ui.Prop {
			return ui.bg(.Selection_Item) if ui.get(mailbox) == (^string)(data)^ else ui.bg(ui.rgba(0))
		}, name),
		ui.hover({ui.bg(.Hover)}),
		ui.on_click(proc(name: ^string) {
			ui.set(mailbox, name^)
			ui.set(selected, 0)
			ui.set(drawer, false)
		}, name),
		// The arrows move through the mailboxes (a list box is one Tab
		// stop); the one focused shows, as the click would.
		ui.on_focus(proc(_: ui.Event, data: rawptr) -> bool {
			name := (^string)(data)^
			if ui.peek(mailbox) != name {
				ui.set(mailbox, name)
				ui.set(selected, 0)
			}
			return false
		}, name),
		ui.text({name^, ui.grow(1)}),
		ui.text({ui.reactive_text(proc(name: ^string) -> string {
				n := ui.get(unread_counts[name^]) if name^ in unread_counts else 0
				return fmt.tprint(n) if n > 0 else ""
			}, name), ui.color(.Text_Secondary), ui.text_size(.SM)}),
	})
}
sidebar :: proc() -> ui.Node {
	list := make([dynamic]ui.Arg, context.temp_allocator)
	append(&list, ui.aria_role("listbox"), ui.label("Mailboxes"), ui.gap(2))
	for &name in boxes {append(&list, mailbox_row(&name))}
	return ui.column({
		ui.w(210), ui.h_full(), ui.pt(44), ui.px(10), ui.gap(2), ui.bg(.Surface_Sunken),
		ui.row({ui.pb(10), ui.button({
				ui.grow(1), ui.on_click(proc() {compose()}),
				ui.tooltip(fmt.tprintf("Write a new message (%s)", ui.shortcut_text("cmd+n", context.temp_allocator))),
				"New Message",
			})}),
		ui.column(list[:]),
	})
}

// The message list: virtualized, a row per message of the mailbox shown.
row_height :: proc() -> f32 {return 52 if ui.peek(density) == "compact" else 72}
is_selected :: proc(rec: ^Record) -> bool {return ui.get(selected) == int(rec.id)}
// A row per message, keyed by its record: archiving one moves the rows
// after it up, as they are, rather than every row below showing the next.
message_row :: proc(r: ui.Row) -> ui.Node {
	rec := ui.record(messages, r.key)
	m := ui.peek_record(rec)
	return ui.row({
		ui.id(fmt.tprintf("message-%d", rec.id)), ui.ref(rows), ui.aria_role("option"),
		// Read as one name, as a mail app's rows are: whether it is unread,
		// who, what, when.
		ui.label(proc(rec: ^Record) -> string {
			m := ui.read_record(rec)
			return fmt.tprintf("%s%s, %s, %s%s", "Unread, " if m.unread else "", m.from, m.subject, m.date, ", Starred" if m.starred else "")
		}, rec),
		ui.selected(is_selected, rec),
		ui.w_full(), ui.h(row_height()), ui.pl(6), ui.pr(14), ui.py(8), ui.gap(0),
		ui.reactive_style(proc(data: rawptr) -> ui.Prop {
			return ui.bg(.Selection_Item) if is_selected((^Record)(data)) else ui.bg(ui.rgba(0))
		}, rec),
		ui.hover({ui.bg(.Hover)}),
		ui.on_click(open, rec),
		// The arrows move focus through the rows; the one focused opens, as
		// a mail app's selection follows it.
		ui.on_focus(proc(_: ui.Event, data: rawptr) -> bool {open((^Record)(data));return false}, rec),
		ui.context_menu(message_menu, rec),
		// The unread dot, in a gutter of its own: sender, subject and
		// preview line up whether it shows or not.
		ui.text({
			ui.reactive_text(proc(rec: ^Record) -> string {return "●" if ui.read_record(rec).unread else ""}, rec),
			ui.color(.Accent), ui.text_size(8), ui.aria_hidden(), ui.w(14), ui.shrink(0), ui.pt(5), ui.align("center"),
		}),
		ui.column({
			ui.grow(1), ui.min_w(0), ui.gap(2),
			ui.row({
				ui.gap(6), ui.items(.Center),
				ui.text({m.from, ui.bold(), ui.grow(1), ui.min_w(0), ui.truncate()}),
				ui.text({m.date, ui.color(.Text_Tertiary), ui.text_size(.SM), ui.shrink(0)}),
			}),
			ui.text({m.subject, ui.min_w(0), ui.truncate()}),
			ui.show(proc() -> bool {return ui.get(density) == "comfortable"}, proc() -> ui.Node {
				m := ui.peek_record((^Record)(context.user_ptr))
				return ui.text({m.preview, ui.color(.Text_Secondary), ui.text_size(.SM), ui.min_w(0), ui.truncate()})
			}, nil, rec),
		}),
	})
}
message_menu :: proc() -> ui.Node {
	rec := (^Record)(context.user_ptr)
	return ui.column({
		ui.menu_item("Reply", {ui.on_click(reply, rec)}),
		ui.menu_item("Unstar" if ui.peek_record(rec).starred else "Star", {ui.on_click(toggle_star, rec)}),
		ui.menu_item("Mark as Unread", {ui.on_click(mark_unread, rec)}),
		ui.div({ui.h(1), ui.my(4), ui.bg(.Border_Subtle)}),
		ui.menu_item("Archive", {ui.on_click(proc(rec: ^Record) {move(rec, "Archive")}, rec)}),
		ui.menu_item("Move to Trash", {ui.on_click(proc(rec: ^Record) {move(rec, "Trash")}, rec)}),
	})
}
list_offset: ui.Scroll
list_pane :: proc() -> ui.Node {
	if list_offset == nil {list_offset = ui.scroll()}
	return ui.column({
		// The whole window when it shows one pane at a time.
		ui.reactive_style(proc(_: rawptr) -> ui.Prop {return ui.w(ui.pct(100)) if laid_out() == .Narrow else ui.w(360)}),
		ui.h_full(), ui.bg(.Surface_Base),
		ui.row({
			ui.w_full(), ui.pt(40), ui.px(12), ui.pb(8), ui.gap(8), ui.items(.Center),
			// The mailboxes, while the window is too narrow for the sidebar.
			ui.show(proc() -> bool {return laid_out() != .Wide}, proc() -> ui.Node {
				return ui.button({ui.tooltip("Mailboxes"), ui.on_click(proc() {ui.set(drawer, true)}), ui.shrink(0), "☰"})
			}),
			ui.input({ui.id("search"), query, ui.label("Search"), ui.placeholder("Search"), ui.grow(1)}),
		}),
		ui.list({count = shown.count, key = ui.record_key, row = message_row, data = shown, height = row_height(), offset = list_offset}, {
			ui.id("messages"), ui.aria_role("listbox"), ui.label("Messages"), ui.scrollbar(), ui.w_full(), ui.grow(1),
			// One Tab stop; the arrows, Page Up and Down, Home and End move
			// through the messages, as a mail app's list does.
			ui.list_keys(),
		}),
		// What the last action did; a screen reader says it as it changes.
		ui.text({status, ui.id("status"), ui.aria_role("status"), ui.px(14), ui.py(6), ui.color(.Text_Secondary), ui.text_size(.SM), ui.truncate(), ui.min_w(0)}),
	})
}

// The open message: its header, actions and selectable body.
has_open: ui.Int
// A text of the open message, by `read`: "" while none is open.
Read :: proc(m: ^Message) -> string
field :: proc(read: Read) -> ui.Prop {
	// The proc itself is the text's data.
	return ui.reactive_text(proc(read: ^u8) -> string {
		rec := open_record()
		return (cast(Read)rawptr(read))(ui.read_record(rec)) if rec != nil else ""
	}, (^u8)(rawptr(read)))
}
action :: proc(label: union {
		string,
		ui.Prop,
	}, tip: string, run: proc(rec: ^Record), id := "") -> ui.Node {
	args := make([dynamic]ui.Arg, context.temp_allocator)
	if id != "" {append(&args, ui.id(id))}
	append(&args, ui.tooltip(tip), ui.on_click(proc(run: rawptr) {
		if rec := open_now(); rec != nil {(cast(proc(rec: ^Record))run)(rec)}
	}, rawptr(run)))
	switch l in label {
	case string:
		append(&args, l)
	case ui.Prop:
		append(&args, ui.text({l}))
	}
	return ui.button(args[:])
}
open_message :: proc(_: int) -> ui.Node {
	// Another message reads from its top.
	scrolled := ui.use_new(ui.Scroll)
	scrolled^ = ui.scroll()
	ui.use_effect(proc(s: ^ui.Scroll) {
		ui.get(selected)
		ui.set(s^, 0)
	}, scrolled)
	return ui.column({
		ui.grow(1), ui.pt(40), ui.px(28), ui.gap(12),
		// The actions wrap onto a second line in a narrow pane; Back
		// returns to the list when the window shows one pane.
		ui.row({
			ui.aria_role("toolbar"), ui.label("Message"), ui.gap(8), ui.flex_wrap(),
			ui.show(proc() -> bool {return laid_out() == .Narrow}, proc() -> ui.Node {
				return ui.button({ui.tooltip("Back to the messages"), ui.on_click(proc() {ui.set(selected, 0)}), "‹ Back"})
			}),
			action("Reply", "Reply to the sender", reply),
			action(field(proc(m: ^Message) -> string {return "Unstar" if m.starred else "Star"}), "Flag it to find it again", toggle_star),
			action(field(proc(m: ^Message) -> string {return "Mark as Unread" if !m.unread else "Mark as Read"}), "Mark it read or unread", toggle_read, "read"),
			action("Archive", "Move it out of the inbox", proc(rec: ^Record) {move(rec, "Archive")}),
			action("Delete", "Move it to the trash", proc(rec: ^Record) {move(rec, "Trash")}),
		}),
		ui.text({field(proc(m: ^Message) -> string {return m.subject}), ui.id("subject"), ui.heading(1), ui.text_size(.XL), ui.bold(), ui.wrap()}),
		ui.rich({
			ui.wrap(),
			ui.span({field(proc(m: ^Message) -> string {return m.from}), ui.bold()}),
			ui.span({field(proc(m: ^Message) -> string {return fmt.tprintf("  <%s>", m.email)}), ui.color(.Text_Secondary)}),
			ui.span({field(proc(m: ^Message) -> string {return fmt.tprintf("  ·  %s", m.date)}), ui.color(.Text_Tertiary)}),
		}),
		ui.div({ui.h(1), ui.bg(.Border_Subtle)}),
		ui.scroll({
			ui.grow(1), ui.basis(0), ui.w_full(), ui.scrollbar(), ui.offset(scrolled^),
			// The body, read and selected as a document.
			ui.column({
				ui.selectable(), ui.label("Message body"), ui.gap(12),
				ui.text({field(proc(m: ^Message) -> string {return m.body}), ui.wrap(), ui.line_height(22)}),
			}),
		}),
	})
}
detail_pane :: proc() -> ui.Node {
	if has_open == nil {has_open = ui.computed(proc() -> int {return 1 if open_record() != nil else 0})}
	return ui.column({
		ui.label("Message"), ui.grow(1), ui.h_full(), ui.bg(.Surface_Raised),
		// Keyed by whether a message is open, not which: moving to the next
		// message changes the texts in place rather than building the pane
		// again.
		ui.presence({value = has_open, content = proc(open: int) -> ui.Node {
				return open_message(open) if open != 0 else ui.div({})
			}}),
		ui.show(proc() -> bool {return open_record() == nil}, proc() -> ui.Node {
			return ui.column({
				ui.grow(1), ui.w_full(), ui.items(.Center), ui.justify(.Center),
				ui.text({"No message selected", ui.color(.Text_Tertiary)}),
			})
		}),
	})
}

// Writing a message: a sheet with the recipients, the subject and a
// spellchecked body.
compose_field :: proc(label: string, value: ui.Str) -> ui.Node {
	return ui.row({
		ui.w_full(), ui.gap(8), ui.items(.Center),
		ui.text({label, ui.w(64), ui.shrink(0), ui.color(.Text_Secondary)}),
		ui.input({value, ui.label(label), ui.grow(1)}),
	})
}
compose_sheet :: proc() -> ui.Node {
	return ui.modal(composing, {
		ui.label("New Message"), ui.w(560), ui.gap(10),
		ui.text({"New Message", ui.text_size(.LG), ui.bold()}),
		compose_field("To", draft_to),
		compose_field("Subject", draft_subject),
		ui.textarea({
			ui.id("body"), draft_body, ui.label("Message"), ui.placeholder("Write your message"),
			ui.spellcheck(spellcheck), ui.w_full(), ui.h(220),
		}),
		ui.row({
			ui.gap(8), ui.justify(.End),
			ui.button({ui.on_click(proc() {ui.set(composing, false)}), "Cancel"}),
			ui.button({ui.id("send"), ui.on_click(send), "Send"}),
		}),
	})
}

// The settings window's content: a label and a button per option, the
// chosen one highlighted.
Choice :: struct {
	value:     ui.Str,
	key, name: string,
}
choice :: proc(label: string, choices: []Choice) -> ui.Node {
	args := make([dynamic]ui.Arg, context.temp_allocator)
	append(&args, ui.gap(8), ui.items(.Center), ui.text({label, ui.w(88), ui.shrink(0), ui.color(.Text_Secondary)}))
	for &c in choices {
		append(&args, ui.button({
			ui.on_click(proc(c: ^Choice) {ui.set(c.value, c.key)}, &c),
			ui.reactive_style(proc(data: rawptr) -> ui.Prop {
				c := (^Choice)(data)
				return ui.bg(.Selection_Item) if ui.get(c.value) == c.key else ui.bg(.Button_Bg)
			}, &c),
			c.name,
		}))
	}
	return ui.row(args[:])
}
appearances, densities: []Choice
settings :: proc() -> ui.Node {
	if appearances == nil {
		appearances = slice_clone([]Choice{{appearance, "system", "System"}, {appearance, "light", "Light"}, {appearance, "dark", "Dark"}})
		densities = slice_clone([]Choice{{density, "comfortable", "Comfortable"}, {density, "compact", "Compact"}})
	}
	return ui.column({
		ui.w_full(), ui.h_full(), ui.p(24), ui.gap(14), ui.bg(.Surface_Base),
		ui.text({"Settings", ui.text_size(.LG), ui.bold()}),
		choice("Appearance", appearances),
		ui.checkbox({ui.label("Check spelling while typing"), ui.value(spellcheck)}),
		choice("Density", densities),
	})
}
slice_clone :: proc(s: []Choice) -> []Choice {
	out := make([]Choice, len(s))
	copy(out, s)
	return out
}
_ :: strings
